//! Mise à jour intégrée, côté appli : une requête vers GitHub au lancement, puis une par jour pour une appli en fond (si
//! le réglage le permet), la pastille bleue, le bandeau et « Voir la mise à jour » quand une version plus récente existe,
//! puis le dialogue de la fenêtre de l'appli (`dialogues/MiseAJour.svelte`), qui télécharge, vérifie et installe seulement
//! sur demande.
//!
//! Le téléchargement est une tâche du socle ([`taches`](super::taches)) : il montre sa progression et s'annule jusqu'au
//! remplacement des fichiers. Une mise à jour demandée qui n'aboutit pas ne laisse rien et se note au journal. L'appli
//! fermée avant ce remplacement n'est pas mise à jour ; fermée pendant, elle attend qu'il finisse et ne se rouvre pas
//! ([`Arret`]).
//!
//! Une appli occupée (une partie, un calcul) peut refuser la mise à jour : voir
//! [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour). Elle peut aussi fermer sa file jusqu'à la
//! relance : voir [`Appli::pendant_mise_a_jour`](super::Appli::pendant_mise_a_jour).

use std::any::Any;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::mises_a_jour::{self, MiseAJour};
use crate::{Dossier, Reglages, identite, journal};
use serde::Serialize;
use serde::de::IgnoredAny;
use tauri::{AppHandle, Emitter, Manager, State};
use ureq::Agent;

use super::fermeture::{Arret, Remplacement};
#[cfg(feature = "droits")]
use super::suivi_mise_a_jour::Muet;
use super::suivi_mise_a_jour::{ANNULEE, Flux, ParTache, Source, Suivi};
use super::veille::{PAUSE, Veille};
use super::{Etat, FENETRE, icone, installation};

/// La mise à jour trouvée, s'il y en a une.
#[derive(Default)]
pub struct Disponible(Mutex<Option<MiseAJour>>);

impl Disponible {
    fn lire(&self) -> Option<MiseAJour> {
        self.0.lock().ok().and_then(|m| m.clone())
    }

    /// Faux pour la version déjà annoncée : redite chaque jour, elle rouvrirait le bandeau rangé par « Plus tard ».
    fn est_nouvelle(&self, maj: &MiseAJour) -> bool {
        self.lire().is_none_or(|connue| connue.version != maj.version)
    }
}

/// La fonction de l'appli qui dit si elle est occupée : `Some(raison)` quand une mise à jour doit attendre.
pub(super) type Empechement<A = AppHandle> = Box<dyn Fn(&A) -> Option<String> + Send + Sync>;

/// Ce que l'appli retient jusqu'à la relance ; sa file se rouvre quand il disparaît.
pub(super) type Retenue = Box<dyn Any + Send>;

/// La fonction de l'appli qui ferme sa file pendant la mise à jour, ou dit pourquoi elle ne le peut pas.
pub(super) type Suspension<A = AppHandle> = Box<dyn Fn(&A) -> Result<Retenue, String> + Send + Sync>;

/// Ce que dit l'appli quand elle est occupée sans dire pourquoi.
const OCCUPEE: &str = "l'appli est occupée";

/// Les fonctions enregistrées par [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour) et
/// [`Appli::pendant_mise_a_jour`](super::Appli::pendant_mise_a_jour), s'il y en a.
/// Générique pour se tester sans fenêtre ; l'appli les reçoit avec son `AppHandle`.
pub(super) struct Occupation<A = AppHandle> {
    empechement: Option<Empechement<A>>,
    suspension: Option<Suspension<A>>,
}

impl<A> Occupation<A> {
    pub(super) fn new(empechement: Option<Empechement<A>>) -> Self {
        Self {
            empechement,
            suspension: None,
        }
    }

    pub(super) fn avec_suspension(self, suspension: Option<Suspension<A>>) -> Self {
        Self { suspension, ..self }
    }

    /// `Ok` si l'appli peut se mettre à jour maintenant (ou si elle n'a rien enregistré) ; sinon le message que le
    /// dialogue de mise à jour affiche tel quel, avec la raison donnée par l'appli.
    fn verifier(&self, app: &A) -> Result<(), String> {
        match self.empechement.as_ref().and_then(|occupee| occupee(app)) {
            Some(raison) => Err(refus(&raison)),
            None => Ok(()),
        }
    }

    /// La même question, posée une dernière fois, puis l'appli ferme sa file : plus rien n'y démarre tant que ce qui
    /// est rendu vit.
    fn retenir(&self, app: &A) -> Result<Option<Retenue>, String> {
        self.verifier(app)?;
        self.suspension
            .as_ref()
            .map(|suspendre| suspendre(app).map_err(|raison| refus(&raison)))
            .transpose()
    }
}

/// Le refus que le dialogue montre, avec la raison de l'appli.
fn refus(raison: &str) -> String {
    let raison = raison.trim();
    let raison = if raison.is_empty() { OCCUPEE } else { raison };
    format!("mise à jour impossible pour l'instant : {raison}")
}

/// L'accord de l'appli, demandé deux fois : avant le téléchargement, puis juste avant de remplacer l'exe (une partie a pu
/// commencer entre les deux).
trait Accord {
    /// L'appli peut-elle se mettre à jour maintenant ?
    fn demander(&self) -> Result<(), String>;

    /// La seconde fois. Une appli qui sait fermer sa file le fait ici.
    fn retenir(&self) -> Result<(), String> {
        self.demander()
    }
}

/// Une simple question, sans file à fermer : la copie élevée, qui n'a pas d'interface.
impl<F: Fn() -> Result<(), String>> Accord for F {
    fn demander(&self) -> Result<(), String> {
        self()
    }
}

/// L'accord de l'appli ouverte. Ce qu'elle retient se rouvre avec lui : une mise à jour qui n'aboutit pas ne laisse pas
/// l'appli bloquée.
struct DeLAppli<'a, A> {
    app: &'a A,
    occupation: &'a Occupation<A>,
    arret: &'a Arret,
    retenue: RefCell<Option<Retenue>>,
    remplacement: RefCell<Option<Remplacement<'a>>>,
}

impl<'a, A> DeLAppli<'a, A> {
    fn new(app: &'a A, occupation: &'a Occupation<A>, arret: &'a Arret) -> Self {
        Self {
            app,
            occupation,
            arret,
            retenue: RefCell::new(None),
            remplacement: RefCell::new(None),
        }
    }

    /// L'appli s'arrête : sa file reste fermée jusqu'au bout. L'arrêt, lui, n'attend plus le remplacement.
    fn garder_jusqu_a_l_arret(self) {
        std::mem::forget(self.retenue);
    }
}

impl<A> Accord for DeLAppli<'_, A> {
    fn demander(&self) -> Result<(), String> {
        self.occupation.verifier(self.app)
    }

    fn retenir(&self) -> Result<(), String> {
        let retenue = self.occupation.retenir(self.app)?;
        self.remplacement
            .replace(Some(self.arret.commencer_un_remplacement()?));
        self.retenue.replace(retenue);
        Ok(())
    }
}

/// Le client HTTPS du socle (`crate::http`), délais bornés.
fn client(delai: Duration) -> Agent {
    crate::http::client(delai)
}

/// Le zip d'une mise à jour, demandé à GitHub. Le délai borne tout, de la connexion au dernier octet.
fn depuis_github(paquet: &mises_a_jour::Paquet) -> Source {
    let (adresse, taille) = (paquet.adresse.clone(), paquet.taille);
    Box::new(move || {
        let reponse = client(Duration::from_secs(600))
            .get(&adresse)
            .call()
            .map_err(|e| e.to_string())?;
        Ok(Box::new(
            reponse.into_body().into_with_config().limit(taille).reader(),
        ))
    })
}

/// Ce que GitHub répond sur la dernière version publiée : son JSON, rien si l'appli n'a encore rien publié, ou
/// pourquoi la réponse manque.
fn lire_reponse(reponse: Result<String, ureq::Error>) -> Result<Option<String>, String> {
    match reponse {
        Ok(json) if serde_json::from_str::<IgnoredAny>(&json).is_err() => {
            Err("la réponse de GitHub est illisible".to_owned())
        }
        Ok(json) => Ok(Some(json)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        // Le message de Windows, sans le préfixe d'ureq.
        Err(ureq::Error::Io(e)) => Err(e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// Demande à GitHub la dernière version publiée : son JSON, rien si l'appli n'a encore rien publié, ou pourquoi la
/// réponse manque.
fn demander() -> Result<Option<String>, String> {
    let reponse = client(Duration::from_secs(30))
        .get(mises_a_jour::adresse_derniere_release())
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string());
    lire_reponse(reponse)
}

/// Une recherche qui échoue se note au journal, d'elle-même comme à la demande.
fn noter_echec(dossier: &Dossier, raison: &str) {
    journal::consigner(
        dossier,
        "mise à jour",
        &format!("recherche impossible : {raison}"),
    );
}

/// Une mise à jour demandée et non installée se note au journal, avec sa raison.
fn noter_arret(dossier: &Dossier, maj: &MiseAJour, raison: &str) {
    let version = mises_a_jour::ecrire_version(maj.version);
    let raison = sans_adresse_ni_chemin(raison);
    journal::consigner(
        dossier,
        "mise à jour",
        &format!("version {version} non installée : {raison}"),
    );
}

/// Un texte où chaque adresse et chaque chemin complet devient « … » : l'adresse d'un téléchargement est signée, un
/// chemin porte souvent le nom du compte. Un nom de fichier seul reste.
fn sans_adresse_ni_chemin(texte: &str) -> String {
    let mut propre = String::with_capacity(texte.len());
    let mut reste = texte;
    let mut dans_un_mot = false;
    while let Some(lettre) = reste.chars().next() {
        // Le « s:/ » de « https:/ » n'est pas un lecteur.
        let fin = if dans_un_mot { None } else { fin_a_taire(reste) };
        propre.push(if fin.is_some() { '…' } else { lettre });
        dans_un_mot = fin.is_none() && lettre.is_alphanumeric();
        reste = reste.get(fin.unwrap_or(lettre.len_utf8())..).unwrap_or_default();
    }
    propre
}

/// Où finit l'adresse ou le chemin complet qui commence ce texte ; rien s'il n'en commence pas. Un chemin peut contenir
/// des espaces : il va jusqu'à un caractère que Windows refuse dans un nom, ou au guillemet qui le ferme.
fn fin_a_taire(texte: &str) -> Option<usize> {
    let commence = |debut: &str| {
        texte
            .get(..debut.len())
            .is_some_and(|d| d.eq_ignore_ascii_case(debut))
    };
    if commence("https://") || commence("http://") {
        let fin = |c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '»');
        return Some(texte.find(fin).unwrap_or(texte.len()));
    }
    let lecteur = matches!(texte.as_bytes(), [l, b':', b'\\' | b'/', ..] if l.is_ascii_alphabetic());
    if !lecteur && !commence(r"\\") {
        return None;
    }
    let mut lettres = texte.char_indices().peekable();
    while let Some((i, lettre)) = lettres.next() {
        let finit = match lettre {
            // Celui d'un lecteur est suivi d'une barre.
            ':' => !matches!(lettres.peek(), Some((_, '\\' | '/'))),
            _ => lettre.is_control() || matches!(lettre, '"' | '<' | '>' | '|' | '»'),
        };
        if finit {
            return texte.get(..i).map(|chemin| chemin.trim_end().len());
        }
    }
    Some(texte.len())
}

/// Une mise à jour trouvée : gardée, signalée par l'icône et par l'événement `mise-a-jour`.
fn annoncer(app: &AppHandle, maj: MiseAJour) {
    let version = mises_a_jour::ecrire_version(maj.version);
    if let Ok(mut place) = app.state::<Disponible>().0.lock() {
        *place = Some(maj);
    }
    icone::changer(app, |etat| {
        etat.information = Some(format!("mise à jour {version} disponible"));
    });
    let _ = app.emit_to(FENETRE, "mise-a-jour", version);
}

/// Au lancement : vide le dossier de travail, puis, si le réglage le permet, cherche une mise à jour sans bloquer
/// l'appli. Une appli en fond cherche ensuite une fois par jour ([`Veille`]). Une seule requête vers GitHub à chaque
/// fois ; rien n'est téléchargé. Une recherche qui échoue se note au journal, sans rien montrer : être hors ligne n'est
/// pas une erreur.
pub(super) fn veiller(app: &AppHandle, dossier: &Dossier) {
    mises_a_jour::nettoyer(&mises_a_jour::dossier_travail(dossier));
    // X.Y.Z, ou X.Y.Z-essai.N : une version d'essai se voit proposer la version publiée qu'elle prépare.
    let Some(actuelle) = mises_a_jour::lire_actuelle(identite::version()) else {
        return;
    };
    let app = app.clone();
    let dossier = dossier.clone();
    std::thread::spawn(move || {
        let mut veille = Veille::default();
        loop {
            let reponse = veille.tour(
                SystemTime::now(),
                || Reglages::charger(&dossier).chercher_mises_a_jour,
                demander,
                |raison| noter_echec(&dossier, raison),
            );
            if let Some(maj) = reponse.and_then(|json| mises_a_jour::analyser(&json, actuelle))
                && app.state::<Disponible>().est_nouvelle(&maj)
            {
                annoncer(&app, maj);
            }
            if !identite::en_fond() {
                return;
            }
            std::thread::sleep(PAUSE);
        }
    });
}

/// L'ancien nom de la recherche automatique. Le socle la lance lui-même : une appli n'a pas à l'appeler.
#[deprecated(
    since = "2.24.0",
    note = "le socle lance lui-même la recherche ; retire cet appel"
)]
pub fn chercher_au_lancement(app: &AppHandle, dossier: &Dossier) {
    veiller(app, dossier);
}

/// « Vérifier maintenant » : la même recherche, à la demande de l'utilisateur, que le réglage soit coché ou
/// non. Rend la version trouvée, ou rien quand l'appli est à jour ; rien n'est téléchargé.
#[tauri::command(rename = "socle_chercher_mise_a_jour")]
pub async fn chercher_mise_a_jour(
    app: AppHandle,
    etat: State<'_, Etat>,
) -> Result<Option<InfosMiseAJour>, String> {
    let actuelle = mises_a_jour::lire_actuelle(identite::version())
        .ok_or_else(|| "la version de l'appli est illisible".to_owned())?;
    let json = tauri::async_runtime::spawn_blocking(demander)
        .await
        .map_err(|e| format!("la recherche a été interrompue : {e}"))?
        .map_err(|raison| {
            noter_echec(&etat.dossier, &raison);
            format!("recherche impossible : {raison}")
        })?;
    let Some(maj) = json.and_then(|json| mises_a_jour::analyser(&json, actuelle)) else {
        return Ok(None);
    };
    let infos = infos(&maj);
    annoncer(&app, maj);
    Ok(Some(infos))
}

/// Ce que l'interface affiche d'une mise à jour.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosMiseAJour {
    nom: &'static str,
    actuelle: &'static str,
    pub version: String,
    taille: u64,
}

fn infos(maj: &MiseAJour) -> InfosMiseAJour {
    InfosMiseAJour {
        nom: identite::nom(),
        actuelle: identite::version(),
        version: mises_a_jour::ecrire_version(maj.version),
        taille: maj.paquet.taille,
    }
}

#[tauri::command(rename = "socle_mise_a_jour_disponible")]
pub fn mise_a_jour_disponible(disponible: State<'_, Disponible>) -> Option<InfosMiseAJour> {
    disponible.lire().as_ref().map(infos)
}

/// Montre la mise à jour : la fenêtre de l'appli revient au premier plan et ouvre son dialogue.
pub fn montrer(app: &AppHandle) {
    super::ramener(app);
    let _ = app.emit_to(FENETRE, "aller-a", "mise-a-jour");
}

/// Ouvre la page de la release dans le navigateur : seulement une page du dépôt de l'appli.
#[tauri::command(rename = "socle_voir_notes")]
pub fn voir_notes(disponible: State<'_, Disponible>) -> Result<(), String> {
    let maj = disponible
        .lire()
        .ok_or_else(|| "aucune mise à jour connue".to_owned())?;
    if !maj.page.starts_with(&format!("{}/", mises_a_jour::depot())) {
        return Err("adresse de la page refusée".to_owned());
    }
    Command::new(super::explorateur())
        .arg(&maj.page)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("le navigateur n'a pas pu être ouvert : {e}"))
}

/// Télécharge, vérifie et installe la mise à jour là où tourne l'exe, puis relance l'appli. À la moindre erreur,
/// rien n'a changé et le message dit pourquoi. Une appli occupée (voir
/// [`Appli::empecher_mise_a_jour`](super::Appli::empecher_mise_a_jour)) refuse avant le téléchargement, et de
/// nouveau juste avant l'installation. À ce moment, l'appli ferme aussi sa file jusqu'à la relance, si elle sait le faire
/// ([`Appli::pendant_mise_a_jour`](super::Appli::pendant_mise_a_jour)).
///
/// Jusqu'au remplacement des fichiers, une tâche montre la progression et s'annule. Une appli élevée en permanence n'en
/// a pas : sa mise à jour se fait tout entière dans une copie élevée de l'exe.
#[tauri::command(rename = "socle_installer_mise_a_jour")]
pub async fn installer_mise_a_jour(app: AppHandle) -> Result<(), String> {
    let maj = app
        .state::<Disponible>()
        .lire()
        .ok_or_else(|| "aucune mise à jour connue".to_owned())?;
    let dossier = app.state::<Etat>().dossier.clone();
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let (occupation, arret) = (app.state::<Occupation>(), app.state::<Arret>());
        let accord = DeLAppli::new(&app, &occupation, &arret);
        let installe = remplacer(&app, &maj, &dossier, &exe, &accord)?;
        installation::relancer(&app, &installe)?;
        accord.garder_jusqu_a_l_arret();
        Ok(())
    })
    .await
    .map_err(|e| format!("mise à jour interrompue : {e}"))?
}

/// Remplace l'exe, ici ou dans une copie élevée. Rend l'exe à lancer.
fn remplacer(
    app: &AppHandle,
    maj: &MiseAJour,
    dossier: &Dossier,
    exe: &std::path::Path,
    accord: &dyn Accord,
) -> Result<PathBuf, String> {
    #[cfg(feature = "droits")]
    if dossier.reserve().is_some() && !super::installation::est_eleve() {
        return demander_a_la_copie(maj, dossier, accord);
    }
    let mut suivi = ParTache::new(app, libelle(maj));
    mener(maj, dossier, exe, accord, &mut suivi, depuis_github(&maj.paquet))
}

/// Le nom de la tâche du téléchargement. `dialogues/MiseAJour.svelte` la reconnaît à ce libellé : les deux changent
/// ensemble.
fn libelle(maj: &MiseAJour) -> String {
    format!("Mise à jour {}", mises_a_jour::ecrire_version(maj.version))
}

/// La mise à jour d'une appli élevée dont l'interface n'a pas les droits : une copie élevée de l'exe la fait, après
/// l'accord de Windows. Une appli devenue occupée pendant ce temps n'est pas relancée.
#[cfg(feature = "droits")]
fn demander_a_la_copie(maj: &MiseAJour, dossier: &Dossier, accord: &dyn Accord) -> Result<PathBuf, String> {
    let installe = accord
        .demander()
        .and_then(|()| {
            let rien = serde_json::Value::Null;
            super::droits::lancer_la_copie(dossier, super::droits::METTRE_A_JOUR, &rien)
        })
        .and_then(|reponse| {
            let installe = reponse.get("installe").and_then(serde_json::Value::as_str);
            installe
                .map(PathBuf::from)
                .ok_or_else(|| "réponse illisible de la mise à jour".to_owned())
        })
        .inspect_err(|raison| noter_arret(dossier, maj, raison))?;
    accord.retenir().map_err(|raison| {
        format!("La mise à jour est installée, elle prendra effet au prochain lancement : {raison}")
    })?;
    Ok(installe)
}

/// Dans la copie élevée : cherche elle-même la dernière version publiée et l'installe. Rien de ce que dit
/// l'interface (adresse, version) n'est repris.
#[cfg(feature = "droits")]
pub(super) fn mettre_a_jour_eleve(_demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    let actuelle = mises_a_jour::lire_actuelle(identite::version())
        .ok_or_else(|| "la version de l'appli est illisible".to_owned())?;
    let maj = demander()?
        .and_then(|json| mises_a_jour::analyser(&json, actuelle))
        .ok_or_else(|| "aucune version plus récente n'est publiée".to_owned())?;
    let source = depuis_github(&maj.paquet);
    let installe = installer(&maj, &dossier, &exe, &|| Ok(()), &mut Muet, source)?;
    Ok(serde_json::json!({ "installe": installe.to_string_lossy() }))
}

/// [`installer`] pour la fenêtre : un arrêt, échec ou annulation, termine la tâche et se note au journal.
fn mener(
    maj: &MiseAJour,
    dossier: &Dossier,
    exe: &std::path::Path,
    accord: &dyn Accord,
    suivi: &mut dyn Suivi,
    source: Source,
) -> Result<PathBuf, String> {
    installer(maj, dossier, exe, accord, suivi, source).map_err(|raison| {
        suivi.clore(Err(&raison));
        let raison = if suivi.annulee() {
            ANNULEE.to_owned()
        } else {
            raison
        };
        noter_arret(dossier, maj, &raison);
        raison
    })
}

/// Télécharge le zip et le vérifie. L'annulation rend une erreur, comme un échec : le suivi dit laquelle des deux.
fn telecharger(
    paquet: &mises_a_jour::Paquet,
    zip: &std::path::Path,
    suivi: &mut dyn Suivi,
    source: Source,
) -> Result<(), String> {
    suivi.avancer(None, "connexion à GitHub");
    let mut flux =
        Flux::ouvrir(source, paquet.taille, suivi).map_err(|e| format!("téléchargement impossible : {e}"))?;
    mises_a_jour::recevoir(&mut flux, paquet, zip).map_err(|e| format!("téléchargement refusé : {e}"))
}

/// L'accord de l'appli se demande avant le téléchargement, puis juste avant de remplacer l'exe ; `suivi` s'annule
/// jusque-là.
fn installer(
    maj: &MiseAJour,
    dossier: &Dossier,
    exe: &std::path::Path,
    accord: &dyn Accord,
    suivi: &mut dyn Suivi,
    source: Source,
) -> Result<PathBuf, String> {
    accord.demander()?;
    if !maj
        .paquet
        .adresse
        .starts_with(&mises_a_jour::prefixe_telechargement())
    {
        return Err("adresse de téléchargement refusée : elle n'est pas une release de ce dépôt".to_owned());
    }
    let dossier_exe = exe
        .parent()
        .ok_or_else(|| "le dossier de l'exe est introuvable".to_owned())?;
    // Appli élevée : l'exe remplacé est celui du dossier réservé, jamais une copie laissée ailleurs.
    if dossier.reserve().is_some() && !crate::installation::meme_dossier(dossier_exe, &dossier.programme()) {
        return Err("installe d'abord l'appli : elle ne se met à jour que dans son dossier".to_owned());
    }
    let travail = mises_a_jour::dossier_travail(dossier);
    std::fs::create_dir_all(&travail).map_err(|e| format!("dossier de travail : {e}"))?;
    // Le zip y est vérifié puis décompressé : ce qui est contrôlé doit rester ce qui sera installé.
    if let Some(raison) = super::non_reservee(dossier) {
        return Err(raison);
    }
    let zip = travail.join(&maj.paquet.nom);
    let installe = telecharger(&maj.paquet, &zip, suivi, source).and_then(|()| {
        suivi.avancer(None, "décompression");
        let mut feu_vert = || {
            accord.retenir()?;
            suivi.clore(Ok("téléchargée et vérifiée"));
            if suivi.annulee() {
                Err(ANNULEE.to_owned())
            } else {
                Ok(())
            }
        };
        let versions = dossier.versions();
        mises_a_jour::installer_zip_au_feu_vert(&zip, dossier_exe, &versions, &travail, &mut feu_vert)
            .map_err(|e| e.0)
    });
    // Ni zip, ni extraction : un arrêt ne laisse rien derrière lui.
    let installe = installe.inspect_err(|_| mises_a_jour::nettoyer(&travail))?;
    journal::consigner(
        dossier,
        "mise à jour",
        &format!(
            "version {} remplacée par la {} ; l'ancienne est gardée dans les sauvegardes",
            identite::version(),
            mises_a_jour::ecrire_version(maj.version)
        ),
    );
    Ok(installe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read, Write};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, mpsc};

    use crate::fenetre::suivi_mise_a_jour::Muet;
    use crate::installation::{INFOS_BUILD, LISTE, nom_exe};
    use sha2::{Digest, Sha256};

    /// Une appli d'essai, sans fenêtre : occupée ou non, et combien de fois on le lui a demandé.
    #[derive(Default)]
    struct AppliEssai {
        en_partie: AtomicBool,
        demandes: AtomicUsize,
    }

    fn occupation_essai() -> Occupation<AppliEssai> {
        Occupation::new(Some(Box::new(|app: &AppliEssai| {
            app.demandes.fetch_add(1, Ordering::SeqCst);
            app.en_partie
                .load(Ordering::SeqCst)
                .then(|| "une partie est en cours".to_owned())
        })))
    }

    /// Un suivi sans fenêtre : ce qui s'est montré, et l'annulation que le test demande quand il veut.
    #[derive(Default)]
    struct SuiviEssai {
        pas: Vec<(Option<f64>, String)>,
        annulation: Arc<AtomicBool>,
        /// Demande l'annulation dès que ce travail se montre.
        annuler_a: &'static str,
        fin: Option<Result<String, String>>,
    }

    impl Suivi for SuiviEssai {
        fn avancer(&mut self, progression: Option<f64>, detail: &str) {
            self.pas.push((progression, detail.to_owned()));
            if detail == self.annuler_a {
                self.annulation.store(true, Ordering::SeqCst);
            }
        }

        fn annulee(&self) -> bool {
            self.annulation.load(Ordering::SeqCst)
        }

        fn clore(&mut self, issue: Result<&str, &str>) {
            self.fin
                .get_or_insert_with(|| issue.map(str::to_owned).map_err(str::to_owned));
        }
    }

    /// Un serveur d'essai : il donne ces octets un par un, puis finit comme le test le veut.
    struct Serveur<F>(Cursor<Vec<u8>>, F);

    impl<F: FnMut() -> std::io::Result<usize>> Read for Serveur<F> {
        fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
            let place = tampon.len().min(1);
            match self.0.read(&mut tampon[..place])? {
                0 => (self.1)(),
                lus => Ok(lus),
            }
        }
    }

    /// Une appli installée pour de vrai dans un dossier temporaire (« exe 1 »), et le zip de sa version 9.9.9
    /// (« exe 2 »).
    struct Essai {
        dossier: Dossier,
        maj: MiseAJour,
        zip: Vec<u8>,
        _temp: tempfile::TempDir,
    }

    impl Essai {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let dossier = Dossier::a(temp.path().join("donnees"));
            std::fs::create_dir_all(dossier.programme()).unwrap();
            let infos = |version: &str| format!("{} {version}", identite::nom());
            let liste = format!("{}\n{INFOS_BUILD}", nom_exe());
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (nom, avant, apres) in [
                (nom_exe().as_str(), "exe 1", "exe 2"),
                (INFOS_BUILD, &infos("1.0.0"), &infos("9.9.9")),
                (LISTE, &liste, &liste),
            ] {
                std::fs::write(dossier.programme().join(nom), avant).unwrap();
                zip.start_file(nom, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(apres.as_bytes()).unwrap();
            }
            let zip = zip.finish().unwrap().into_inner();
            let nom = format!("{}-9.9.9.zip", nom_exe());
            let paquet = mises_a_jour::Paquet {
                adresse: format!("{}v9.9.9/{nom}", mises_a_jour::prefixe_telechargement()),
                nom,
                taille: zip.len().try_into().unwrap(),
                sha256: Sha256::digest(&zip).iter().map(|o| format!("{o:02x}")).collect(),
            };
            let maj = MiseAJour {
                version: (9, 9, 9),
                page: String::new(),
                paquet,
            };
            Self {
                dossier,
                maj,
                zip,
                _temp: temp,
            }
        }

        /// Un serveur qui donne tout le zip.
        fn serveur(&self) -> Source {
            let zip = Cursor::new(self.zip.clone());
            Box::new(move || Ok(Box::new(Serveur(zip, || Ok(0)))))
        }

        fn jouer(&self, suivi: &mut SuiviEssai, source: Source) -> Result<PathBuf, String> {
            self.jouer_si(&|| Ok(()), suivi, source)
        }

        fn jouer_si(
            &self,
            accord: &dyn Accord,
            suivi: &mut SuiviEssai,
            source: Source,
        ) -> Result<PathBuf, String> {
            let exe = self.dossier.programme().join(nom_exe());
            mener(&self.maj, &self.dossier, &exe, accord, suivi, source)
        }

        fn exe(&self) -> String {
            std::fs::read_to_string(self.dossier.programme().join(nom_exe())).unwrap()
        }

        fn journal(&self) -> String {
            std::fs::read_to_string(self.dossier.journal()).unwrap_or_default()
        }

        /// La version en place n'a pas bougé, et il ne reste ni zip, ni extraction, ni copie gardée.
        fn verifier_intact(&self) {
            assert_eq!(self.exe(), "exe 1");
            assert!(!self.dossier.versions().exists(), "aucune copie gardée");
            let travail = self.dossier.travail_mise_a_jour();
            assert!(!travail.exists(), "le dossier de travail reste");
        }
    }

    #[test]
    fn le_telechargement_se_suit_puis_ne_s_annule_plus() {
        let essai = Essai::new();
        let mut suivi = SuiviEssai::default();
        essai.jouer(&mut suivi, essai.serveur()).unwrap();
        assert_eq!(essai.exe(), "exe 2");
        assert!(essai.dossier.versions().join("1.0.0").is_dir());
        let vus: Vec<f64> = suivi.pas.iter().filter_map(|(p, _)| *p).collect();
        // Un octet à la fois, mais un message par pour cent au plus.
        assert!((50..=101).contains(&vus.len()), "{} messages", vus.len());
        assert!(vus.is_sorted(), "{vus:?}");
        assert_eq!(vus.last(), Some(&1.0));
        assert!(matches!(suivi.fin, Some(Ok(_))), "{:?}", suivi.fin);
    }

    #[test]
    fn une_annulation_repond_meme_quand_le_serveur_se_tait() {
        // Avant sa réponse, puis au milieu du transfert.
        for repond in [false, true] {
            let essai = Essai::new();
            let (atteindre, silence) = mpsc::channel();
            let (garder_le_silence, fin_du_silence) = mpsc::channel::<()>();
            let se_taire = move || {
                atteindre.send(()).unwrap();
                let _ = fin_du_silence.recv();
                Ok(0)
            };
            let debut = Cursor::new(essai.zip[..essai.zip.len() / 2].to_vec());
            let source: Source = Box::new(move || {
                if !repond {
                    let _ = se_taire();
                    return Err("aucune réponse".to_owned());
                }
                Ok(Box::new(Serveur(debut, se_taire)))
            });
            let annulation = Arc::new(AtomicBool::new(false));
            let mut suivi = SuiviEssai {
                annulation: Arc::clone(&annulation),
                ..SuiviEssai::default()
            };
            let (rendre, rendu) = mpsc::channel();
            let issue = std::thread::scope(|fils| {
                fils.spawn(|| rendre.send(essai.jouer(&mut suivi, source)).unwrap());
                silence.recv_timeout(Duration::from_secs(10)).unwrap();
                annulation.store(true, Ordering::SeqCst);
                let issue = rendu.recv_timeout(Duration::from_secs(5));
                drop(garder_le_silence);
                issue
            });
            assert_eq!(issue, Ok(Err(ANNULEE.to_owned())), "serveur joint : {repond}");
            essai.verifier_intact();
            assert!(
                essai
                    .journal()
                    .contains("version 9.9.9 non installée : mise à jour annulée"),
                "{}",
                essai.journal()
            );
        }
    }

    #[test]
    fn une_annulation_juste_avant_le_remplacement_compte_encore() {
        let essai = Essai::new();
        let mut suivi = SuiviEssai {
            annuler_a: "décompression",
            ..SuiviEssai::default()
        };
        assert_eq!(essai.jouer(&mut suivi, essai.serveur()), Err(ANNULEE.to_owned()));
        essai.verifier_intact();
    }

    #[test]
    fn apres_une_annulation_un_second_essai_aboutit() {
        let essai = Essai::new();
        let mut suivi = SuiviEssai {
            annuler_a: "téléchargement",
            ..SuiviEssai::default()
        };
        essai.jouer(&mut suivi, essai.serveur()).unwrap_err();
        essai.verifier_intact();
        essai.jouer(&mut SuiviEssai::default(), essai.serveur()).unwrap();
        assert_eq!(essai.exe(), "exe 2");
    }

    #[test]
    fn un_echec_se_note_au_journal_et_ne_laisse_rien() {
        // Un serveur injoignable, puis un transfert coupé en route.
        let coupure = || Err(std::io::Error::other("réseau coupé"));
        for (joint, raison) in [
            (false, "téléchargement impossible : réseau coupé"),
            (true, "téléchargement refusé : réseau coupé"),
        ] {
            let essai = Essai::new();
            let debut = Cursor::new(essai.zip[..essai.zip.len() / 2].to_vec());
            let source: Source = Box::new(move || match joint {
                false => Err("réseau coupé".to_owned()),
                true => Ok(Box::new(Serveur(debut, coupure))),
            });
            let mut suivi = SuiviEssai::default();
            assert_eq!(essai.jouer(&mut suivi, source), Err(raison.to_owned()));
            assert_eq!(suivi.fin, Some(Err(raison.to_owned())));
            essai.verifier_intact();
            let ligne = format!("version 9.9.9 non installée : {raison}");
            assert!(essai.journal().contains(&ligne), "{}", essai.journal());
        }
    }

    #[test]
    fn occupee_pendant_le_telechargement_rien_n_est_remplace() {
        let essai = Essai::new();
        let demandes = AtomicUsize::new(0);
        let libre = || match demandes.fetch_add(1, Ordering::SeqCst) {
            0 => Ok(()),
            _ => Err("une partie a commencé".to_owned()),
        };
        let mut suivi = SuiviEssai::default();
        assert_eq!(
            essai.jouer_si(&libre, &mut suivi, essai.serveur()),
            Err("une partie a commencé".to_owned())
        );
        assert_eq!(demandes.load(Ordering::SeqCst), 2);
        essai.verifier_intact();
    }

    /// Ce que l'appli d'essai retient : sa file, fermée tant qu'il vit.
    struct FileFermee(Arc<AtomicBool>);

    impl Drop for FileFermee {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }

    /// Une appli libre qui sait fermer sa file, et l'exe en place au moment où elle l'a fermée.
    fn file_a_fermer(essai: &Essai) -> (Occupation<AppliEssai>, Arc<AtomicBool>, Arc<Mutex<Vec<String>>>) {
        let (fermee, vus) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
        let (file, exes) = (Arc::clone(&fermee), Arc::clone(&vus));
        let exe = essai.dossier.programme().join(nom_exe());
        let suspension: Suspension<AppliEssai> = Box::new(move |_| {
            exes.lock().unwrap().push(std::fs::read_to_string(&exe).unwrap());
            file.store(true, Ordering::SeqCst);
            Ok(Box::new(FileFermee(Arc::clone(&file))))
        });
        (occupation_essai().avec_suspension(Some(suspension)), fermee, vus)
    }

    #[test]
    fn la_file_se_ferme_avant_le_remplacement_et_jusqu_a_l_arret() {
        let essai = Essai::new();
        let (occupation, fermee, vus) = file_a_fermer(&essai);
        let (app, arret) = (AppliEssai::default(), Arret::default());
        let accord = DeLAppli::new(&app, &occupation, &arret);
        essai
            .jouer_si(&accord, &mut SuiviEssai::default(), essai.serveur())
            .unwrap();
        assert_eq!(essai.exe(), "exe 2");
        assert!(
            arret.demander(),
            "fermée ici, l'appli attend la fin du remplacement"
        );
        assert_eq!(
            *vus.lock().unwrap(),
            ["exe 1"],
            "fermée une fois, avant le remplacement"
        );
        assert!(fermee.load(Ordering::SeqCst), "la file attend la relance");
        accord.garder_jusqu_a_l_arret();
        assert!(
            fermee.load(Ordering::SeqCst),
            "la file reste fermée jusqu'à l'arrêt"
        );
        assert!(!arret.demander(), "l'arrêt n'attend plus rien");
    }

    #[test]
    fn fermee_pendant_le_telechargement_l_appli_n_est_pas_remplacee() {
        let essai = Essai::new();
        let (occupation, fermee, vus) = file_a_fermer(&essai);
        let (app, arret) = (AppliEssai::default(), Arc::new(Arret::default()));
        // La fenêtre se ferme au dernier octet.
        let (zip, fermeture) = (Cursor::new(essai.zip.clone()), Arc::clone(&arret));
        let source: Source = Box::new(move || {
            Ok(Box::new(Serveur(zip, move || {
                fermeture.demander();
                Ok(0)
            })))
        });
        let accord = DeLAppli::new(&app, &occupation, &arret);
        assert_eq!(
            essai.jouer_si(&accord, &mut SuiviEssai::default(), source),
            Err("l'appli se ferme".to_owned())
        );
        assert_eq!(vus.lock().unwrap().len(), 1);
        assert!(!fermee.load(Ordering::SeqCst), "la file n'est pas restée fermée");
        essai.verifier_intact();
        let ligne = "version 9.9.9 non installée : l'appli se ferme";
        assert!(essai.journal().contains(ligne), "{}", essai.journal());
    }

    #[test]
    fn une_mise_a_jour_qui_n_aboutit_pas_rouvre_la_file() {
        let essai = Essai::new();
        // Un fichier à la place du dossier des versions : l'ancienne ne peut pas être gardée, l'échange échoue.
        std::fs::create_dir_all(essai.dossier.versions().parent().unwrap()).unwrap();
        std::fs::write(essai.dossier.versions(), "").unwrap();
        let (occupation, fermee, vus) = file_a_fermer(&essai);
        let (app, arret) = (AppliEssai::default(), Arret::default());
        let accord = DeLAppli::new(&app, &occupation, &arret);
        essai
            .jouer_si(&accord, &mut SuiviEssai::default(), essai.serveur())
            .unwrap_err();
        assert_eq!(vus.lock().unwrap().len(), 1, "la file s'était fermée");
        drop(accord);
        assert!(!fermee.load(Ordering::SeqCst), "l'appli reprend");
        assert_eq!(essai.exe(), "exe 1");
    }

    #[test]
    fn une_file_qui_ne_peut_pas_se_fermer_refuse_la_mise_a_jour() {
        let essai = Essai::new();
        let occupation = occupation_essai()
            .avec_suspension(Some(Box::new(|_| Err("un rendu vient de commencer".to_owned()))));
        let app = AppliEssai::default();
        assert_eq!(
            essai.jouer_si(
                &DeLAppli::new(&app, &occupation, &Arret::default()),
                &mut SuiviEssai::default(),
                essai.serveur()
            ),
            Err("mise à jour impossible pour l'instant : un rendu vient de commencer".to_owned())
        );
        assert_eq!(app.demandes.load(Ordering::SeqCst), 2);
        essai.verifier_intact();
    }

    #[test]
    fn une_appli_occupee_garde_sa_file_ouverte() {
        let essai = Essai::new();
        let (occupation, _, vus) = file_a_fermer(&essai);
        let app = AppliEssai::default();
        app.en_partie.store(true, Ordering::SeqCst);
        let arret = Arret::default();
        let accord = DeLAppli::new(&app, &occupation, &arret);
        assert!(accord.retenir().is_err());
        assert!(vus.lock().unwrap().is_empty());
    }

    #[test]
    fn le_journal_ne_garde_ni_adresse_ni_chemin() {
        let essai = Essai::new();
        for (raison, note) in [
            (
                "configured for https only: http://exemple.fr/a.zip?sig=PRIVE",
                "configured for https only: …",
            ),
            (
                r"Aria.exe introuvable dans « C:\Users\Zoé PRIVE\.Aria\programme »",
                "Aria.exe introuvable dans « … »",
            ),
            (
                r"\\?\D:\PRIVE\cache\eleve : Accès refusé. (os error 5)",
                "… : Accès refusé. (os error 5)",
            ),
            ("e:/PRIVE/a.zip", "…"),
            (
                "« Aria.exe » n'a pas pu être remplacé : Accès refusé. (os error 5)",
                "« Aria.exe » n'a pas pu être remplacé : Accès refusé. (os error 5)",
            ),
        ] {
            noter_arret(&essai.dossier, &essai.maj, raison);
            let journal = essai.journal();
            assert!(!journal.contains("PRIVE"), "{journal}");
            let ligne = format!("version 9.9.9 non installée : {note}\"");
            assert!(journal.contains(&ligne), "{ligne} dans {journal}");
        }
    }

    #[test]
    fn la_tache_porte_le_libelle_que_le_dialogue_attend() {
        assert_eq!(libelle(&Essai::new().maj), "Mise à jour 9.9.9");
    }

    #[test]
    fn un_echec_de_recherche_va_au_journal() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        noter_echec(&dossier, "réseau coupé");
        let journal = std::fs::read_to_string(dossier.journal()).unwrap();
        assert!(
            journal.contains("recherche impossible : réseau coupé"),
            "{journal}"
        );
    }

    // Le contrat : une fonction publique se déprécie dans une mineure, et ne part qu'à la majeure suivante. Le nom et la
    // signature se vérifient à la compilation : un test qui pointe vers elle ferait charger à l'exe de test des
    // fonctions de Windows qui demandent le manifeste d'une appli, et aucun test ne partirait.
    #[allow(deprecated)]
    const _: fn(&AppHandle, &Dossier) = chercher_au_lancement;

    #[test]
    fn une_version_deja_annoncee_ne_se_redit_pas() {
        let maj = Essai::new().maj;
        let disponible = Disponible::default();
        assert!(disponible.est_nouvelle(&maj));
        *disponible.0.lock().unwrap() = Some(maj.clone());
        assert!(!disponible.est_nouvelle(&maj));
        let suivante = MiseAJour {
            version: (10, 0, 0),
            ..maj
        };
        assert!(disponible.est_nouvelle(&suivante));
    }

    #[test]
    fn une_recherche_qui_echoue_dit_pourquoi() {
        // GitHub qui refuse (trop de requêtes), puis un réseau coupé.
        let refus = lire_reponse(Err(ureq::Error::StatusCode(403))).unwrap_err();
        assert!(refus.contains("403"), "{refus}");
        let coupe = std::io::Error::new(std::io::ErrorKind::NotConnected, "réseau coupé");
        let raison = lire_reponse(Err(ureq::Error::Io(coupe))).unwrap_err();
        assert_eq!(raison, "réseau coupé");
        // La page d'un portail de connexion, à la place du JSON.
        assert!(lire_reponse(Ok("<html>Connecte-toi</html>".to_owned())).is_err());
    }

    #[test]
    fn une_appli_qui_n_a_rien_publie_n_est_pas_un_echec() {
        assert_eq!(lire_reponse(Err(ureq::Error::StatusCode(404))), Ok(None));
        assert_eq!(lire_reponse(Ok("{}".to_owned())), Ok(Some("{}".to_owned())));
    }

    #[test]
    fn sans_fonction_rien_ne_change() {
        assert_eq!(
            Occupation::<AppliEssai>::new(None).verifier(&AppliEssai::default()),
            Ok(())
        );
    }

    #[test]
    fn une_appli_libre_se_met_a_jour() {
        let app = AppliEssai::default();
        assert_eq!(occupation_essai().verifier(&app), Ok(()));
        assert_eq!(app.demandes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn une_appli_occupee_refuse_avec_sa_raison() {
        let app = AppliEssai::default();
        app.en_partie.store(true, Ordering::SeqCst);
        assert_eq!(
            occupation_essai().verifier(&app),
            Err("mise à jour impossible pour l'instant : une partie est en cours".to_owned())
        );
    }

    #[test]
    fn la_fonction_est_redemandee_a_chaque_fois() {
        let occupation = occupation_essai();
        let app = AppliEssai::default();
        assert!(occupation.verifier(&app).is_ok());
        app.en_partie.store(true, Ordering::SeqCst);
        assert!(occupation.verifier(&app).is_err());
        assert_eq!(app.demandes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn une_raison_vide_est_remplacee() {
        let occupation: Occupation<()> = Occupation::new(Some(Box::new(|()| Some("  ".to_owned()))));
        assert_eq!(
            occupation.verifier(&()),
            Err(format!("mise à jour impossible pour l'instant : {OCCUPEE}"))
        );
    }

    #[test]
    fn une_appli_elevee_ne_met_a_jour_que_son_dossier_reserve() {
        let temp = tempfile::tempdir().unwrap();
        let dossier =
            Dossier::a(temp.path().join("donnees")).avec_programme_reserve(temp.path().join("reserve"));
        let exe = temp.path().join("ailleurs").join("Aria-Essai.exe");
        let maj = MiseAJour {
            version: (9, 9, 9),
            page: String::new(),
            paquet: mises_a_jour::Paquet {
                nom: "Aria-Essai-9.9.9.zip".to_owned(),
                adresse: format!(
                    "{}v9.9.9/Aria-Essai-9.9.9.zip",
                    mises_a_jour::prefixe_telechargement()
                ),
                taille: 1,
                sha256: String::new(),
            },
        };
        let source: Source = Box::new(|| Err("jamais demandé".to_owned()));
        let echec = installer(&maj, &dossier, &exe, &|| Ok(()), &mut Muet, source).unwrap_err();
        assert!(echec.starts_with("installe d'abord l'appli"), "{echec}");
        assert!(
            !dossier.travail_mise_a_jour().exists(),
            "rien n'est préparé ni téléchargé"
        );
    }

    #[test]
    fn occupee_l_installation_s_arrete_avant_le_telechargement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let exe = temp.path().join("programme").join("Aria-Essai.exe");
        let maj = MiseAJour {
            version: (9, 9, 9),
            page: String::new(),
            paquet: mises_a_jour::Paquet {
                nom: "Aria-Essai-9.9.9.zip".to_owned(),
                // Jamais appelée : le refus vient avant toute requête.
                adresse: "https://exemple.invalid/Aria-Essai-9.9.9.zip".to_owned(),
                taille: 1,
                sha256: String::new(),
            },
        };
        let demandes = AtomicUsize::new(0);
        let occupee = || {
            demandes.fetch_add(1, Ordering::SeqCst);
            Err("mise à jour impossible pour l'instant : un banc tourne".to_owned())
        };
        let source: Source = Box::new(|| Err("jamais demandé".to_owned()));
        assert_eq!(
            installer(&maj, &dossier, &exe, &occupee, &mut Muet, source),
            Err("mise à jour impossible pour l'instant : un banc tourne".to_owned())
        );
        assert_eq!(demandes.load(Ordering::SeqCst), 1);
        // Rien n'a été écrit : ni dossier de travail, ni sauvegarde.
        assert!(!dossier.racine().exists());
    }
}

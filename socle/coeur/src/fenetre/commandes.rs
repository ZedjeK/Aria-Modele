//! Les commandes générales du socle que l'interface peut appeler. Chacune figure aussi dans `liste.rs` et dans la
//! capacité de sa fenêtre, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.

use crate::journal::Operation;
use crate::sauvegardes::{self, Sauvegarde};
use crate::{Reglages, ancienne_version, diagnostic, donnees, identite, installation, journal, reprise};
use serde::Serialize;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

use super::Etat;

/// Ce que l'interface affiche de l'appli.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identite {
    nom: &'static str,
    version: &'static str,
    promesse: &'static str,
    en_fond: bool,
    dossier: String,
    /// Où l'appli s'installe : `programme\` dans le dossier de données, ou son dossier réservé.
    programme: String,
    /// Les modules en option activés (`fichiers`…) : l'interface montre leurs réglages.
    modules: Vec<&'static str>,
    /// Les dossiers que « Supprimer aussi mes données » garde, avec ce qu'ils contiennent : le dialogue les nomme.
    garder: Vec<Garde>,
    /// Ce que l'appli range à elle dans son dossier de données : le dialogue le cite avant les fichiers du socle.
    contenu: &'static [&'static str],
}

/// Les réglages propres de l'appli sont-ils privés (`Appli::diagnostic_sans_reglages_propres`) ?
pub struct ReglagesPrives(pub bool);

/// Comment l'appli lit le titre d'une sauvegarde, si elle le dit (`Appli::titre_de_sauvegarde`).
pub struct TitreDeSauvegarde(pub Option<sauvegardes::LireTitre>);

/// L'appli reprend-elle à son nom le démarrage avec Windows de l'ancienne version (`Appli::reprendre_demarrage`) ?
pub struct DemarrageRepris(pub bool);

/// Un dossier gardé à l'effacement des données.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Garde {
    nom: String,
    pourquoi: String,
}

/// Ce que « Supprimer aussi mes données » laisserait en place, au moment où le dialogue s'ouvre ; ou la raison pour
/// laquelle l'appli refuse d'effacer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AGarder {
    garder: Vec<Garde>,
    refus: Option<String>,
}

impl AGarder {
    /// Pour l'interface, la réponse de [`crate::desinstallation::gardes_en_place`].
    pub(super) fn de(gardes: Result<Vec<(String, String)>, String>) -> Self {
        match gardes {
            Ok(gardes) => Self {
                garder: gardes
                    .into_iter()
                    .map(|(nom, pourquoi)| Garde { nom, pourquoi })
                    .collect(),
                refus: None,
            },
            Err(raison) => Self {
                garder: Vec::new(),
                refus: Some(raison),
            },
        }
    }
}

#[tauri::command(async, rename = "socle_gardes")]
pub fn gardes(etat: State<'_, Etat>) -> AGarder {
    AGarder::de(
        super::desinstallation::sans_les_droits(&etat.dossier).and_then(|()| {
            crate::desinstallation::gardes_en_place(&etat.dossier, etat.garder_a_l_effacement)
        }),
    )
}

#[tauri::command(rename = "socle_identite")]
pub fn identite(etat: State<'_, Etat>) -> Identite {
    Identite {
        nom: identite::nom(),
        version: identite::version(),
        promesse: identite::promesse(),
        en_fond: identite::en_fond(),
        dossier: etat.dossier.racine().display().to_string(),
        programme: etat.dossier.programme().display().to_string(),
        modules: modules(),
        garder: etat
            .garder_a_l_effacement
            .iter()
            .map(|&(nom, pourquoi)| Garde {
                nom: nom.to_owned(),
                pourquoi: pourquoi.to_owned(),
            })
            .collect(),
        contenu: etat.contenu_des_donnees,
    }
}

#[tauri::command(rename = "socle_lire_reglages")]
pub fn lire_reglages(etat: State<'_, Etat>) -> Reglages {
    Reglages::charger(&etat.dossier)
}

/// Enregistre les réglages et renvoie ceux qui ont vraiment été écrits (bornes ramenées).
#[tauri::command(rename = "socle_enregistrer_reglages")]
pub fn enregistrer_reglages(
    #[allow(unused_variables)] app: tauri::AppHandle,
    etat: State<'_, Etat>,
    reglages: Reglages,
    avant: Option<Reglages>,
) -> Result<Reglages, String> {
    let reglages = reglages
        .enregistrer_depuis_la_fenetre(avant, &etat.dossier)
        .map_err(|e| format!("réglages non enregistrés : {e}"))?;
    suivre_les_reglages(&app, &etat.dossier, &reglages);
    // Le journal dit déjà quels réglages ont changé (Reglages::enregistrer).
    Ok(reglages)
}

/// Ce qui suit les réglages, qu'ils soient enregistrés ou restaurés d'une sauvegarde.
fn suivre_les_reglages(
    #[allow(unused_variables)] app: &AppHandle,
    #[allow(unused_variables)] dossier: &crate::Dossier,
    #[allow(unused_variables)] reglages: &Reglages,
) {
    // Moins de fichiers récents gardés : la liste se coupe tout de suite. Un échec la laisse plus longue, sans gêne.
    #[cfg(feature = "fichiers")]
    let _ = crate::recents::couper(dossier, reglages.fichiers_recents);
    // Les raccourcis suivent les réglages, même changés autrement que par leur panneau.
    #[cfg(feature = "raccourcis")]
    super::raccourcis::appliquer(app);
}

/// Les dernières opérations du journal, la plus récente d'abord.
#[tauri::command(rename = "socle_lire_journal")]
pub fn lire_journal(etat: State<'_, Etat>) -> Vec<Operation> {
    let mut operations = journal::lire(&etat.dossier);
    operations.reverse();
    operations
}

/// Ouvre le dossier de données dans l'Explorateur. Son chemin est celui que le cœur connaît : l'interface n'en donne
/// aucun, et cette commande n'ouvre donc rien d'autre.
///
/// # Errors
/// Le dossier n'est plus là (l'Explorateur ouvrirait « Documents » à sa place), ou l'Explorateur ne se lance pas.
#[tauri::command(rename = "socle_ouvrir_donnees")]
pub fn ouvrir_donnees(etat: State<'_, Etat>) -> Result<(), String> {
    let dossier = etat.dossier.racine();
    if !dossier.is_dir() {
        return Err(format!(
            "le dossier des données est introuvable : {}",
            donnees::chemin_lisible(dossier)
        ));
    }
    // L'Explorateur rend un code d'erreur même quand il réussit : seul son lancement se juge.
    commande_d_ouverture(dossier)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("le dossier des données n'a pas pu être ouvert : {e}"))
}

/// L'Explorateur, prêt à ouvrir `dossier`. Le chemin est toujours entre guillemets : sans eux, l'Explorateur le coupe à
/// la première virgule et ouvre « Documents ». `Command::arg` n'en met qu'autour d'un chemin qui a une espace.
fn commande_d_ouverture(dossier: &Path) -> Command {
    let mut commande = Command::new(super::explorateur());
    let chemin = donnees::chemin_lisible(dossier);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(&mut commande, format!("\"{chemin}\""));
    #[cfg(not(windows))]
    commande.arg(chemin);
    commande
}

/// Quitte l'appli, icône de notification comprise.
#[tauri::command(rename = "socle_quitter")]
pub fn quitter(app: AppHandle) {
    app.exit(0);
}

/// Le diagnostic à coller dans un signalement de bug : rien n'est envoyé, l'interface le copie dans le
/// presse-papiers. Aucun secret, et le chemin du profil devient `%USERPROFILE%` (voir `crate::diagnostic`).
#[tauri::command(rename = "socle_diagnostic")]
pub fn diagnostic(etat: State<'_, Etat>, prives: State<'_, ReglagesPrives>) -> String {
    let build = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(installation::INFOS_BUILD)))
        .and_then(|chemin| std::fs::read_to_string(chemin).ok());
    let contexte = diagnostic::Contexte {
        build,
        windows: diagnostic::version_windows(),
        webview2: tauri::webview_version().ok(),
        profil: std::env::var("USERPROFILE").ok(),
    };
    if prives.0 {
        diagnostic::texte_sans_reglages_propres(&etat.dossier, &contexte)
    } else {
        diagnostic::texte(&etat.dossier, &contexte)
    }
}

/// Les sauvegardes du dossier de données, la plus récente d'abord, avec leur titre quand l'appli sait le lire. Sur un
/// fil à part : les copies se lisent pour ça.
#[tauri::command(async, rename = "socle_lister_sauvegardes")]
pub fn lister_sauvegardes(etat: State<'_, Etat>, titre: State<'_, TitreDeSauvegarde>) -> Vec<Sauvegarde> {
    let mut copies = sauvegardes::lister(&etat.dossier);
    if let Some(lire) = titre.0 {
        sauvegardes::titrer(&etat.dossier, &mut copies, lire);
    }
    copies
}

/// Restaure une sauvegarde après avoir sauvegardé l'état actuel ; l'interface relit ce qui a pu changer
/// (événement « restauree »).
#[tauri::command(async, rename = "socle_restaurer_sauvegarde")]
pub fn restaurer_sauvegarde(app: AppHandle, etat: State<'_, Etat>, nom: String) -> Result<String, String> {
    let fichier = {
        // Une sauvegarde de `reglages.json` ne se remet pas au milieu d'un enregistrement des réglages.
        let _verrou = Reglages::verrouiller();
        sauvegardes::restaurer(&etat.dossier, &nom)?
    };
    let fichier = donnees::chemin_lisible(&fichier);
    // Les réglages ont pu revenir en arrière : ce qui les suit les relit, comme après un enregistrement.
    suivre_les_reglages(&app, &etat.dossier, &Reglages::charger(&etat.dossier));
    let _ = app.emit("restauree", &fichier);
    Ok(fichier)
}

/// Ce que la restauration d'une sauvegarde changerait, champ par champ, pour un fichier JSON.
#[tauri::command(rename = "socle_comparer_sauvegarde")]
pub fn comparer_sauvegarde(etat: State<'_, Etat>, nom: String) -> Result<sauvegardes::Comparaison, String> {
    sauvegardes::comparer(&etat.dossier, &nom)
}

/// L'interface de la fenêtre principale s'est montée : la surveillance de la fenêtre vide s'arrête, et le journal le
/// note une fois par lancement (« interface montée »). Une autre fenêtre (menu, installation) ne compte pas.
#[tauri::command(rename = "socle_interface_montee")]
pub fn interface_montee(webview: tauri::Webview, etat: State<'_, Etat>) {
    if webview.label() != super::FENETRE {
        return;
    }
    if !etat.interface_montee.swap(true, Ordering::SeqCst) {
        journal::consigner(&etat.dossier, "lancement", "interface montée");
    }
}

/// Au plus tant d'erreurs de l'interface notées par lancement : une erreur répétée à chaque image ne remplit pas le
/// journal.
const ERREURS_INTERFACE_MAX: u32 = 5;

/// Une erreur JavaScript de l'interface, notée au journal en une ligne courte (genre « interface ») ; au-delà de
/// [`ERREURS_INTERFACE_MAX`] par lancement, les suivantes sont ignorées.
#[tauri::command(rename = "socle_erreur_interface")]
pub fn erreur_interface(etat: State<'_, Etat>, message: String) {
    if etat.erreurs_interface.fetch_add(1, Ordering::SeqCst) < ERREURS_INTERFACE_MAX {
        journal::consigner(&etat.dossier, "interface", &ligne_erreur_interface(&message));
    }
}

/// Le message d'une erreur de l'interface, sur une ligne, borné comme celui d'un plantage.
pub(crate) fn ligne_erreur_interface(message: &str) -> String {
    let ligne = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut courte: String = ligne.chars().take(crate::plantage::MESSAGE_MAX).collect();
    if courte.len() < ligne.len() {
        courte.push('…');
    }
    format!("erreur : {courte}")
}

/// La fenêtre principale est-elle affichée (ni cachée, ni réduite) ? L'état de départ du fond animé, qui suit
/// ensuite l'événement `visibilite` : une appli lancée à l'ouverture de session démarre fenêtre cachée.
#[tauri::command(rename = "socle_fenetre_affichee")]
pub fn fenetre_affichee(app: AppHandle) -> bool {
    app.get_webview_window(super::FENETRE)
        .is_none_or(|fenetre| super::affichee(&fenetre))
}

/// Le bilan de la reprise des données d'une ancienne version, si elle a eu lieu.
#[tauri::command(rename = "socle_bilan_reprise")]
pub fn bilan_reprise(etat: State<'_, Etat>) -> Option<reprise::Bilan> {
    reprise::bilan(&etat.dossier)
}

/// Ce qui reste de l'ancienne version, si l'appli en déclare (`Appli::ancienne_version`) ; rien sinon. Hors du fil
/// de l'interface : les tailles et la liste des processus se lisent sur le disque et dans Windows.
#[tauri::command(async, rename = "socle_apercu_ancienne_version")]
pub fn apercu_ancienne_version(
    etat: State<'_, Etat>,
    repris: State<'_, DemarrageRepris>,
) -> Option<ancienne_version::Apercu> {
    let apercu = if repris.0 {
        ancienne_version::apercu_en_reprenant
    } else {
        ancienne_version::apercu
    };
    etat.ancienne.as_ref().map(|restes| ancienne_version::Apercu {
        avertissement: etat.avertissement_ancienne.clone(),
        ..apercu(&etat.dossier, restes)
    })
}

/// Note que la fenêtre a proposé d'elle-même de ranger l'ancienne version : elle ne le refera plus, le rangement
/// reste dans les Paramètres.
#[tauri::command(rename = "socle_ancienne_version_proposee")]
pub fn ancienne_version_proposee(etat: State<'_, Etat>) -> Result<(), String> {
    ancienne_version::noter_proposee(&etat.dossier)
        .map_err(|e| format!("le témoin de la proposition n'a pas pu être écrit : {e}"))
}

/// Range ce qui reste de l'ancienne version dans `sauvegardes\ancienne-version-<date>\`, à la demande de
/// l'utilisateur ; rien n'est supprimé.
#[tauri::command(async, rename = "socle_ranger_ancienne_version")]
pub fn ranger_ancienne_version(
    app: AppHandle,
    etat: State<'_, Etat>,
    repris: State<'_, DemarrageRepris>,
) -> Result<ancienne_version::Rangement, String> {
    let restes = etat
        .ancienne
        .as_ref()
        .ok_or_else(|| "cette appli ne déclare pas d'ancienne version".to_owned())?;
    let range = if repris.0 {
        let range = ancienne_version::ranger_en_reprenant(&etat.dossier, restes);
        // « Démarrer avec Windows » a pu passer au nom de l'appli : sa case et l'alerte de l'icône se relisent.
        super::icone::relire_demarrage(&app);
        let _ = app.emit_to(super::icone::MENU, "etat-icone", ());
        range
    } else {
        ancienne_version::ranger(&etat.dossier, restes)
    };
    range.map_err(|e| format!("rien n'a été rangé : {e}"))
}

/// Les rangements de l'ancienne version encore dans les sauvegardes, avec leur place ; même si l'appli ne déclare plus
/// d'ancienne version, ce qu'elle avait rangé reste à effacer.
#[tauri::command(async, rename = "socle_rangements_ancienne_version")]
pub fn rangements_ancienne_version(etat: State<'_, Etat>) -> Vec<ancienne_version::Conserve> {
    ancienne_version::conserves(&etat.dossier)
}

/// Efface pour de bon un rangement de l'ancienne version, à la demande de l'utilisateur ; rend la place libérée, en
/// octets. Le cœur n'accepte que le nom d'un rangement qu'il a fait.
#[tauri::command(async, rename = "socle_effacer_ancienne_version")]
pub fn effacer_ancienne_version(etat: State<'_, Etat>, nom: String) -> Result<u64, String> {
    ancienne_version::effacer(&etat.dossier, &nom)
}

/// Les modules en option activés, par leur nom.
fn modules() -> Vec<&'static str> {
    vec![
        #[cfg(feature = "fichiers")]
        "fichiers",
        #[cfg(feature = "liens")]
        "liens",
        #[cfg(feature = "notifications")]
        "notifications",
        #[cfg(feature = "raccourcis")]
        "raccourcis",
        #[cfg(feature = "droits")]
        "droits",
        #[cfg(feature = "echanges")]
        "echanges",
    ]
}

#[cfg(test)]
mod tests {
    use super::ligne_erreur_interface;

    #[cfg(windows)]
    #[test]
    fn l_explorateur_recoit_un_chemin_a_virgule_entre_guillemets() {
        let commande =
            super::commande_d_ouverture(std::path::Path::new(r"\\?\C:\Users\Alix,Camille\.Aria-Essai"));
        let arguments: Vec<_> = commande.get_args().collect();
        assert_eq!(arguments, [r#""C:\Users\Alix,Camille\.Aria-Essai""#]);
        assert!(
            commande
                .get_program()
                .to_string_lossy()
                .ends_with(r"\explorer.exe")
        );
    }

    #[test]
    fn une_erreur_de_l_interface_tient_sur_une_ligne_courte() {
        assert_eq!(
            ligne_erreur_interface("TypeError: o.toString\n  is read-only (index.js:3)"),
            "erreur : TypeError: o.toString is read-only (index.js:3)"
        );
        let longue = ligne_erreur_interface(&"é".repeat(400));
        assert_eq!(longue.chars().count(), "erreur : ".chars().count() + 300 + 1);
        assert!(longue.ends_with('…'));
    }
}

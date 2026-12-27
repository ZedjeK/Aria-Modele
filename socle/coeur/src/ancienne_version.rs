//! Ranger ce que l'ancienne version d'une appli a laissé, une fois ses données reprises (contrat, « Reprise des
//! données ») : son exe et ses fichiers à la racine du dossier de données, ses dossiers ailleurs (un cache dans
//! `%LOCALAPPDATA%`), ses entrées de démarrage avec Windows sous un autre nom que celui de l'appli.
//!
//! L'appli déclare ces restes ([`Restes`]) ; le socle ne range rien de lui-même. Avec l'accord de l'utilisateur,
//! tout est déplacé dans `sauvegardes\ancienne-version-<date>\` : rien n'est supprimé, tout se restaure à la main. Ce
//! dossier s'efface ensuite pour de bon, par un second accord ([`effacer`]) : c'est là que la place est rendue.
//! Les entrées de démarrage y sont notées (`demarrage.json`) avant d'être retirées. Celle qui lance déjà l'exe installé
//! peut passer au nom de l'appli au lieu de partir, si l'appli le demande ([`ranger_en_reprenant`]).
//!
//! Garde-fous : rien tant que la reprise n'est pas faite (témoin de [`crate::reprise`]), ni tant qu'un processus
//! tourne depuis un reste ; un nom qui sortirait du dossier, ou que le socle gère (réglages, journal, sauvegardes,
//! cache, secrets, programme), est refusé.
//!
//! Les règles se testent partout ; le registre et la liste des processus ([`windows`]) seulement sous Windows.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::donnees::{
    DOSSIER_CACHE, DOSSIER_PROGRAMME, DOSSIER_SAUVEGARDES, DOSSIER_SECRETS, FICHIER_JOURNAL, FICHIER_RECENTS,
    FICHIER_REGLAGES,
};
use crate::{Dossier, demarrage, identite, installation, journal, reprise};

mod effacer;

pub use effacer::{Conserve, EN_COURS, conserves, effacer};

/// Un rangement et un effacement ne se croisent pas.
static VERROU: Mutex<()> = Mutex::new(());

fn verrou() -> MutexGuard<'static, ()> {
    VERROU.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Le début du nom du dossier de rangement, dans `sauvegardes\`.
pub const PREFIXE: &str = "ancienne-version-";

/// Le bilan écrit dans le dossier de rangement.
pub const NOTE: &str = "rangement.json";

/// Les entrées de démarrage retirées ou reprises, notées dans le dossier de rangement.
pub const NOTE_DEMARRAGE: &str = "demarrage.json";

/// Ce que l'ancienne version a laissé, déclaré par l'appli (`Appli::ancienne_version`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restes {
    /// Fichiers et dossiers à la racine du dossier de données, par leur nom (`Aria-Vault.exe`, `config.json`).
    pub dans_le_dossier: Vec<String>,
    /// Dossiers ou fichiers hors du dossier de données, par leur chemin complet (`%LOCALAPPDATA%\AriaVault`).
    pub ailleurs: Vec<PathBuf>,
    /// Noms des entrées de démarrage avec Windows (`HKCU\…\Run`) de l'ancienne version, quand ils diffèrent du nom
    /// de l'appli. Celle qui porte le nom de l'appli est reprise par l'exe installé (`demarrage::windows::suivre`).
    /// Elles sont retirées ; `Appli::reprendre_demarrage` garde le démarrage de celle qui lance déjà l'exe installé.
    pub demarrage: Vec<String>,
}

/// La nature d'un reste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Genre {
    Fichier,
    Dossier,
    Demarrage,
}

/// Un reste encore présent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reste {
    pub genre: Genre,
    /// Le chemin complet ; pour une entrée de démarrage, son nom.
    pub chemin: String,
    /// Pour une entrée de démarrage, la commande qu'elle lance ; sinon vide.
    pub detail: String,
    /// La taille en octets, contenu compris pour un dossier ; 0 pour une entrée de démarrage.
    pub taille: u64,
}

/// Ce que l'interface montre avant de ranger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    /// La reprise des données est faite : le rangement est possible.
    pub reprise_faite: bool,
    /// Les restes encore présents.
    pub restes: Vec<Reste>,
    /// Les processus qui tournent depuis un reste (leur exe) : à fermer avant de ranger.
    pub en_cours: Vec<String>,
    /// Le rangement a déjà été proposé à l'ouverture de la fenêtre : il ne l'est qu'une fois, puis reste dans les
    /// Paramètres.
    pub proposee: bool,
    /// Ce que l'appli veut dire à l'utilisateur avant le rangement (`Appli::avertir_ancienne_version`).
    pub avertissement: Option<String>,
}

/// Le témoin, dans `cache\`, qui dit que le rangement a déjà été proposé à l'ouverture de la fenêtre.
pub const TEMOIN_PROPOSEE: &str = "ancienne-version-proposee";

/// Note que le rangement a été proposé à l'ouverture de la fenêtre : il ne le sera plus de lui-même.
///
/// # Errors
/// L'écriture du témoin dans `cache\`.
pub fn noter_proposee(dossier: &Dossier) -> io::Result<()> {
    fs::create_dir_all(dossier.cache())?;
    fs::write(dossier.cache().join(TEMOIN_PROPOSEE), b"")
}

/// Ce que le rangement a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rangement {
    /// Le dossier où tout est rangé.
    pub dossier: String,
    /// Ce qui a été rangé, une ligne par reste.
    pub ranges: Vec<String>,
    /// Ce qui ne l'a pas été, avec la raison ; et la note du dossier de rangement, si elle ne s'est pas écrite.
    pub non_ranges: Vec<String>,
}

/// Une entrée de démarrage retirée, notée pour pouvoir la remettre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntreeDemarrage {
    pub nom: String,
    pub commande: String,
}

/// Une ligne de `demarrage.json` pour une appli qui reprend le démarrage : l'entrée, et de quoi la remettre comme elle
/// était.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteDemarrage {
    #[serde(flatten)]
    entree: EntreeDemarrage,
    /// Ce que Windows en notait sous `StartupApproved` (premier octet impair : désactivée), dans la forme d'un fichier
    /// `.reg` ; absent s'il n'en notait rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    etat: Option<String>,
    /// Le nom sous lequel l'entrée est reprise ; absent si elle est retirée.
    #[serde(skip_serializing_if = "Option::is_none")]
    reprise_sous: Option<&'static str>,
}

/// Un chemin sous une forme qui se compare, qu'il existe ou non. Le plus long de ses ancêtres qui existe est canonisé
/// (les noms courts comme `RUNNER~1` y sont dépliés), le reste lui est ajouté tel quel ; puis la forme de
/// `installation::chemin_comparable` (minuscules, sans séparateur final), sans le préfixe `\\?\` que Windows met devant
/// un chemin canonisé. Les jonctions et les liens des ancêtres qui existent sont suivis (`fenetre::fichiers` s'en sert
/// pour qu'un chemin accordé ne mène pas ailleurs).
pub(crate) fn comparable(chemin: &Path) -> String {
    let mut existant = chemin;
    let mut reste = Vec::new();
    while fs::symlink_metadata(existant).is_err() {
        match (existant.parent(), existant.file_name()) {
            (Some(parent), Some(nom)) => {
                reste.push(nom);
                existant = parent;
            }
            _ => break,
        }
    }
    let mut complet = fs::canonicalize(existant).unwrap_or_else(|_| existant.to_path_buf());
    for nom in reste.iter().rev() {
        complet.push(nom);
    }
    let forme = installation::chemin_comparable(&complet);
    match forme.strip_prefix(r"\\?\") {
        Some(reste) if reste.get(1..2) == Some(":") => reste.to_owned(),
        _ => forme,
    }
}

/// Les noms que le socle gère à la racine du dossier de données : jamais rangés.
const RESERVES: [&str; 7] = [
    FICHIER_REGLAGES,
    FICHIER_JOURNAL,
    FICHIER_RECENTS,
    DOSSIER_SAUVEGARDES,
    DOSSIER_CACHE,
    DOSSIER_SECRETS,
    DOSSIER_PROGRAMME,
];

impl Restes {
    /// Les restes sont-ils sûrs à ranger ? Un nom d'un seul élément, sans `..` ni séparateur, que le socle ne gère
    /// pas ; un chemin complet hors du dossier de données, qui ne le contient pas ; une entrée de démarrage qui n'est
    /// pas celle de l'appli.
    ///
    /// # Errors
    /// Le premier reste refusé, avec la raison.
    pub fn verifier(&self, dossier: &Dossier) -> Result<(), String> {
        for nom in &self.dans_le_dossier {
            verifier_nom(nom)?;
        }
        let racine = comparable(dossier.racine());
        for chemin in &self.ailleurs {
            if !chemin.is_absolute() || chemin.parent().is_none() {
                return Err(format!(
                    "« {} » : un chemin complet est attendu, hors d'une racine",
                    chemin.display()
                ));
            }
            let forme = comparable(chemin);
            if reprise::est_dans(&forme, &racine) || reprise::est_dans(&racine, &forme) {
                return Err(format!(
                    "« {} » : le dossier de données ne se range pas par ce chemin",
                    chemin.display()
                ));
            }
        }
        for nom in &self.demarrage {
            if nom.trim().is_empty() {
                return Err("une entrée de démarrage sans nom".to_owned());
            }
            if nom.eq_ignore_ascii_case(demarrage::nom_valeur()) {
                return Err(format!(
                    "« {nom} » est l'entrée de l'appli elle-même : l'exe installé la reprend"
                ));
            }
        }
        Ok(())
    }

    /// Les fichiers et dossiers déclarés, en chemins complets.
    fn chemins(&self, dossier: &Dossier) -> Vec<PathBuf> {
        self.dans_le_dossier
            .iter()
            .map(|nom| dossier.racine().join(nom))
            .chain(self.ailleurs.iter().cloned())
            .collect()
    }
}

fn verifier_nom(nom: &str) -> Result<(), String> {
    let refuse = |raison: &str| Err(format!("« {nom} » : {raison}"));
    if nom.trim().is_empty() || nom == "." || nom == ".." {
        return refuse("un nom de fichier ou de dossier est attendu");
    }
    if nom.contains(['\\', '/', ':']) {
        return refuse("un nom seul est attendu, sans chemin");
    }
    // Windows ignore un point ou une espace en fin de nom : « programme. » serait programme\.
    if nom.ends_with(['.', ' ']) {
        return refuse("un nom ne finit ni par un point ni par une espace");
    }
    if RESERVES.iter().any(|r| r.eq_ignore_ascii_case(nom)) {
        return refuse("le socle le gère, il ne se range pas");
    }
    Ok(())
}

/// La taille d'un fichier, ou d'un dossier et de tout ce qu'il contient ; les liens ne sont pas suivis, ce qui ne se
/// lit pas compte pour rien.
fn taille(chemin: &Path) -> u64 {
    let Ok(infos) = fs::symlink_metadata(chemin) else {
        return 0;
    };
    if infos.is_dir() {
        fs::read_dir(chemin)
            .map(|entrees| entrees.flatten().map(|e| taille(&e.path())).sum())
            .unwrap_or(0)
    } else {
        infos.len()
    }
}

/// Les exes de `processus` lancés depuis un des `chemins` (le fichier lui-même, ou un fichier rangé dedans).
fn lances_depuis(chemins: &[PathBuf], processus: &[PathBuf]) -> Vec<String> {
    let chemins: Vec<String> = chemins.iter().map(|c| comparable(c)).collect();
    processus
        .iter()
        .filter(|exe| {
            let exe = comparable(exe);
            chemins.iter().any(|c| reprise::est_dans(&exe, c))
        })
        .map(|exe| exe.display().to_string())
        .collect()
}

/// Les entrées de démarrage de l'utilisateur, une à une : leur commande sous `Run`, et l'état que Windows en note sous
/// `StartupApproved` (rien tant que l'utilisateur n'y a pas touché).
pub(crate) trait Registre {
    fn commande(&self, nom: &str) -> io::Result<Option<String>>;
    fn etat(&self, nom: &str) -> io::Result<Option<Vec<u8>>>;
    /// Écrit la commande, ou retire l'entrée.
    fn poser_commande(&self, nom: &str, commande: Option<&str>) -> io::Result<()>;
    /// Écrit l'état, ou le retire.
    fn poser_etat(&self, nom: &str, etat: Option<&[u8]>) -> io::Result<()>;
}

/// Ce qui reste de l'ancienne version, et ce qui empêcherait de le ranger.
pub fn apercu(dossier: &Dossier, restes: &Restes) -> Apercu {
    apercu_avec(dossier, restes, &systeme::CLES, &systeme::processus(), false)
}

/// [`apercu`], pour une appli qui reprend à son nom le démarrage avec Windows de l'ancienne version : l'entrée reprise
/// le dit (voir [`ranger_en_reprenant`]).
pub fn apercu_en_reprenant(dossier: &Dossier, restes: &Restes) -> Apercu {
    let reprendre = demarrage_se_reprend(identite::en_fond(), dossier);
    apercu_avec(dossier, restes, &systeme::CLES, &systeme::processus(), reprendre)
}

/// L'appli peut-elle reprendre à son nom le démarrage de l'ancienne version ? Pas si elle n'est pas en arrière-plan :
/// elle n'a pas de case pour montrer ce démarrage ni pour le couper. Ni si elle est élevée en permanence : Windows ne
/// lance pas un tel exe depuis `Run`, son démarrage est une tâche planifiée.
fn demarrage_se_reprend(en_fond: bool, dossier: &Dossier) -> bool {
    en_fond && dossier.reserve().is_none()
}

/// Une entrée de démarrage de l'ancienne version, vue par une appli qui peut en reprendre une.
struct Entree {
    nom: String,
    commande: String,
    etat: Option<Vec<u8>>,
    /// Elle passe au nom de l'appli ; les autres sont retirées.
    reprise: bool,
}

impl Entree {
    fn active(&self) -> bool {
        demarrage::est_actif(Some(&self.commande), self.etat.as_deref())
    }
}

fn exe_installe(dossier: &Dossier) -> PathBuf {
    dossier.programme().join(installation::nom_exe())
}

/// Les entrées déclarées encore là. Une seule passe au nom de l'appli : une qui lance déjà l'exe installé, et de
/// plusieurs, la première activée. Aucune si l'appli a déjà la sienne, qui l'emporte.
fn entrees_a_ranger(dossier: &Dossier, restes: &Restes, registre: &dyn Registre) -> io::Result<Vec<Entree>> {
    let mut entrees = Vec::new();
    for nom in &restes.demarrage {
        if let Some(commande) = registre.commande(nom)? {
            entrees.push(Entree {
                nom: nom.clone(),
                commande,
                etat: registre.etat(nom)?,
                reprise: false,
            });
        }
    }
    let sienne = registre.commande(demarrage::nom_valeur())?;
    if sienne.is_none_or(|commande| commande.trim().is_empty()) {
        let installe = exe_installe(dossier);
        let choisie = entrees
            .iter_mut()
            .filter(|entree| demarrage::lance(&entree.commande, &installe))
            .min_by_key(|entree| !entree.active());
        if let Some(entree) = choisie {
            entree.reprise = true;
        }
    }
    Ok(entrees)
}

pub(crate) fn apercu_avec(
    dossier: &Dossier,
    restes: &Restes,
    registre: &dyn Registre,
    processus: &[PathBuf],
    reprendre: bool,
) -> Apercu {
    let mut liste = Vec::new();
    for chemin in restes.chemins(dossier) {
        let Ok(infos) = fs::symlink_metadata(&chemin) else {
            continue;
        };
        liste.push(Reste {
            genre: if infos.is_dir() {
                Genre::Dossier
            } else {
                Genre::Fichier
            },
            chemin: chemin.display().to_string(),
            detail: String::new(),
            taille: taille(&chemin),
        });
    }
    let a_reprendre = reprendre.then(|| entrees_a_ranger(dossier, restes, registre).ok());
    let demarrages: Vec<(String, String)> = match a_reprendre.flatten() {
        Some(entrees) => entrees
            .into_iter()
            .map(|entree| {
                let suite = if entree.reprise {
                    ", repris au nom de l'appli"
                } else {
                    ""
                };
                (entree.nom, format!("{}{suite}", entree.commande))
            })
            .collect(),
        None => restes
            .demarrage
            .iter()
            .filter_map(|nom| Some((nom.clone(), registre.commande(nom).ok()??)))
            .collect(),
    };
    liste.extend(demarrages.into_iter().map(|(nom, detail)| Reste {
        genre: Genre::Demarrage,
        chemin: nom,
        detail,
        taille: 0,
    }));
    Apercu {
        reprise_faite: reprise::bilan(dossier).is_some(),
        en_cours: lances_depuis(&restes.chemins(dossier), processus),
        restes: liste,
        proposee: dossier.cache().join(TEMOIN_PROPOSEE).exists(),
        avertissement: None,
    }
}

/// Le dossier de rangement : `sauvegardes\ancienne-version-<date>\`, avec un numéro s'il existe déjà.
fn dossier_de_rangement(dossier: &Dossier) -> PathBuf {
    let base = format!("{PREFIXE}{}", crate::maintenant().unix_timestamp());
    let mut chemin = dossier.sauvegardes().join(&base);
    let mut numero = 2;
    while chemin.exists() {
        chemin = dossier.sauvegardes().join(format!("{base}-{numero}"));
        numero += 1;
    }
    chemin
}

/// « Le système ne peut pas déplacer le fichier vers un lecteur de disque différent » (`ERROR_NOT_SAME_DEVICE`).
const AUTRE_DISQUE: i32 = 17;

/// Le renommage a-t-il échoué parce que `vers` est sur un autre disque ?
fn est_un_autre_disque(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::CrossesDevices || e.raw_os_error() == Some(AUTRE_DISQUE)
}

/// Déplace `de` vers `vers` : un renommage, ou, seulement d'un disque à l'autre, une copie puis une suppression. Un
/// renommage refusé pour une autre raison (fichier ouvert, destination prise) ne supprime rien : le reste est dit
/// « non rangé » et reste entier.
fn deplacer(de: &Path, vers: &Path) -> io::Result<()> {
    if let Some(parent) = vers.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(de, vers) {
        Err(e) if est_un_autre_disque(&e) => deplacer_en_copiant(de, vers),
        resultat => resultat,
    }
}

/// Le premier lien, jonction ou autre entrée qui n'est ni un fichier ni un dossier ordinaire sous `dossier`.
fn premier_special(dossier: &Path) -> io::Result<Option<PathBuf>> {
    for entree in fs::read_dir(dossier)? {
        let entree = entree?;
        let genre = entree.file_type()?;
        if genre.is_symlink() || !(genre.is_file() || genre.is_dir()) {
            return Ok(Some(entree.path()));
        }
        if genre.is_dir()
            && let Some(special) = premier_special(&entree.path())?
        {
            return Ok(Some(special));
        }
    }
    Ok(None)
}

/// Copie `de` dans `vers`, puis supprime `de`, pour un autre disque. La copie ne suit pas les liens : un reste qui en
/// contient un n'est pas déplacé du tout, plutôt que de supprimer ce qui n'a pas été copié. Rien n'est supprimé avant
/// que la copie soit complète, et une copie qui échoue ne laisse pas sa moitié.
fn deplacer_en_copiant(de: &Path, vers: &Path) -> io::Result<()> {
    let genre = fs::symlink_metadata(de)?;
    if genre.is_symlink() {
        return Err(io::Error::other(
            "c'est un lien : il ne se copie pas d'un disque à l'autre",
        ));
    }
    let existait = vers.exists();
    if genre.is_dir() {
        if let Some(special) = premier_special(de)? {
            return Err(io::Error::other(format!(
                "contient un lien ou une entrée spéciale ({}) : rien n'est déplacé",
                special.display()
            )));
        }
        if let Err(e) = reprise::copier_dossier(de, vers, &[]) {
            if !existait {
                let _ = fs::remove_dir_all(vers);
            }
            return Err(e);
        }
        fs::remove_dir_all(de).map_err(|e| {
            io::Error::other(format!(
                "copié dans {}, mais l'original n'a pas pu être retiré en entier : {e}",
                vers.display()
            ))
        })
    } else {
        if let Err(e) = fs::copy(de, vers) {
            if !existait {
                let _ = fs::remove_file(vers);
            }
            return Err(e);
        }
        fs::remove_file(de)
    }
}

/// Range les restes de l'ancienne version dans `sauvegardes\ancienne-version-<date>\` : les entrées de démarrage y
/// sont notées puis retirées, les fichiers et dossiers y sont déplacés. Un reste qui ne se range pas n'arrête pas
/// les autres : il est dit dans le bilan. Le bilan va au journal et dans le dossier de rangement ; s'il ne s'écrit
/// pas dans ce dossier, il le dit, et le journal garde la liste de ce qui est rangé.
///
/// # Errors
/// Les restes sont refusés ([`Restes::verifier`]), la reprise n'est pas faite, un processus tourne depuis un reste,
/// ou le dossier de rangement ne peut pas être créé : rien n'est rangé.
pub fn ranger(dossier: &Dossier, restes: &Restes) -> Result<Rangement, String> {
    ranger_avec(dossier, restes, &systeme::CLES, &systeme::processus(), false)
}

/// [`ranger`], pour une appli qui reprend à son nom le démarrage avec Windows de l'ancienne version
/// (`Appli::reprendre_demarrage`). L'entrée déclarée qui lance déjà l'exe installé, sous un autre nom, passe au nom de
/// l'appli, activée ou désactivée comme elle l'était ; elle n'est retirée qu'une fois la nouvelle écrite et relue.
///
/// L'entrée est retirée, comme par [`ranger`], si l'appli a déjà la sienne, si elle n'est pas en arrière-plan ou si
/// elle est élevée en permanence.
///
/// # Errors
/// Celles de [`ranger`], ou des entrées de démarrage qui ne se lisent pas : rien n'est rangé.
pub fn ranger_en_reprenant(dossier: &Dossier, restes: &Restes) -> Result<Rangement, String> {
    let reprendre = demarrage_se_reprend(identite::en_fond(), dossier);
    ranger_avec(dossier, restes, &systeme::CLES, &systeme::processus(), reprendre)
}

/// Note les entrées de démarrage dans le dossier de rangement, avant d'en changer une.
fn noter_demarrage(cible: &Path, entrees: &impl Serialize) -> Result<(), String> {
    let note = serde_json::to_string_pretty(entrees).map_err(|e| e.to_string())?;
    crate::donnees::ecrire_entier(&cible.join(NOTE_DEMARRAGE), note.as_bytes())
        .map_err(|e| format!("les entrées de démarrage n'ont pas pu être notées : {e}"))
}

/// Écrit l'entrée au nom de l'appli, puis la relit. L'état d'abord : sans lui, une entrée désactivée démarrerait.
///
/// # Errors
/// Une écriture refusée, ou une entrée relue autrement qu'écrite : ce qui était là avant est remis.
fn reprendre_entree(registre: &dyn Registre, commande: &str, etat: Option<&[u8]>) -> io::Result<()> {
    let nom = demarrage::nom_valeur();
    let (commande_avant, etat_avant) = (registre.commande(nom)?, registre.etat(nom)?);
    let ecrite = registre
        .poser_etat(nom, etat)
        .and_then(|()| registre.poser_commande(nom, Some(commande)))
        .and_then(|()| {
            let relue = (registre.commande(nom)?, registre.etat(nom)?);
            if (relue.0.as_deref(), relue.1.as_deref()) == (Some(commande), etat) {
                Ok(())
            } else {
                Err(io::Error::other("l'entrée relue n'est pas celle écrite"))
            }
        });
    ecrite.map_err(|e| {
        // La commande avant l'état, pour la même raison qu'à l'écriture.
        let remise = registre
            .poser_commande(nom, commande_avant.as_deref())
            .and_then(|()| registre.poser_etat(nom, etat_avant.as_deref()));
        match remise {
            Ok(()) => e,
            Err(suite) => io::Error::other(format!("{e} ; la nouvelle n'a pas pu être défaite : {suite}")),
        }
    })
}

/// Retire une entrée, puis son état : dans l'autre ordre, une entrée désactivée qui reste redémarrerait.
///
/// # Errors
/// Ce qui en reste, en clair.
fn retirer_entree(registre: &dyn Registre, nom: &str) -> Result<(), String> {
    registre
        .poser_commande(nom, None)
        .map_err(|e| format!("l'ancienne entrée n'a pas pu être retirée : {e}"))?;
    registre.poser_etat(nom, None).map_err(|e| {
        format!("l'ancienne entrée est retirée, mais pas la note que Windows en garde (sans effet) : {e}")
    })
}

/// Note les entrées de démarrage, puis les retire, sauf celle qui passe au nom de l'appli. Où que l'opération s'arrête,
/// l'exe installé démarre comme l'utilisateur l'avait choisi : au pire deux entrées de même état le lancent, et le
/// rangement suivant retire l'ancienne.
fn ranger_le_demarrage(
    dossier: &Dossier,
    registre: &dyn Registre,
    entrees: &[Entree],
    cible: &Path,
    bilan: &mut Rangement,
) -> Result<(), String> {
    if entrees.is_empty() {
        return Ok(());
    }
    let notes: Vec<NoteDemarrage> = entrees
        .iter()
        .map(|entree| NoteDemarrage {
            entree: EntreeDemarrage {
                nom: entree.nom.clone(),
                commande: entree.commande.clone(),
            },
            etat: entree.etat.as_ref().map(|octets| {
                let octets: Vec<String> = octets.iter().map(|octet| format!("{octet:02x}")).collect();
                octets.join(",")
            }),
            reprise_sous: entree.reprise.then(demarrage::nom_valeur),
        })
        .collect();
    noter_demarrage(cible, &notes)?;
    let commande = demarrage::commande_pour(&exe_installe(dossier));
    for entree in entrees {
        let nom = format!("démarrage avec Windows « {} »", entree.nom);
        let fait = if entree.reprise {
            if let Err(e) = reprendre_entree(registre, &commande, entree.etat.as_deref()) {
                bilan.non_ranges.push(format!(
                    "{nom} : pas repris au nom de l'appli, l'entrée reste telle quelle : {e}"
                ));
                continue;
            }
            let fait = format!(
                "{nom} repris au nom de l'appli (« {} »), toujours {}",
                demarrage::nom_valeur(),
                if entree.active() { "activé" } else { "désactivé" }
            );
            // Sans attendre le bilan : un arrêt pendant que les fichiers se rangent laisse cette ligne.
            journal::consigner(dossier, "ancienne version", &fait);
            fait
        } else {
            format!("{nom} ({})", entree.commande)
        };
        match retirer_entree(registre, &entree.nom) {
            Ok(()) => bilan.ranges.push(fait),
            Err(e) => bilan.non_ranges.push(format!("{fait} ; {e}")),
        }
    }
    Ok(())
}

/// Note les entrées de démarrage, puis les retire.
fn retirer_le_demarrage(
    registre: &dyn Registre,
    restes: &[Reste],
    cible: &Path,
    bilan: &mut Rangement,
) -> Result<(), String> {
    let entrees: Vec<EntreeDemarrage> = restes
        .iter()
        .filter(|r| r.genre == Genre::Demarrage)
        .map(|r| EntreeDemarrage {
            nom: r.chemin.clone(),
            commande: r.detail.clone(),
        })
        .collect();
    if entrees.is_empty() {
        return Ok(());
    }
    noter_demarrage(cible, &entrees)?;
    for entree in &entrees {
        match retirer_entree(registre, &entree.nom) {
            Ok(()) => bilan.ranges.push(format!(
                "démarrage avec Windows « {} » ({})",
                entree.nom, entree.commande
            )),
            Err(e) => bilan
                .non_ranges
                .push(format!("démarrage avec Windows « {} » : {e}", entree.nom)),
        }
    }
    Ok(())
}

pub(crate) fn ranger_avec(
    dossier: &Dossier,
    restes: &Restes,
    registre: &dyn Registre,
    processus: &[PathBuf],
    reprendre: bool,
) -> Result<Rangement, String> {
    let _verrou = verrou();
    restes.verifier(dossier)?;
    let a_reprendre = reprendre
        .then(|| entrees_a_ranger(dossier, restes, registre))
        .transpose()
        .map_err(|e| format!("les entrées de démarrage ne se lisent pas : {e}"))?;
    let apercu = apercu_avec(dossier, restes, registre, processus, reprendre);
    if !apercu.reprise_faite {
        return Err("la reprise des données de l'ancienne version n'est pas encore faite".to_owned());
    }
    if !apercu.en_cours.is_empty() {
        return Err(format!(
            "l'ancienne version tourne encore ({}) : ferme-la d'abord",
            apercu.en_cours.join(", ")
        ));
    }
    if apercu.restes.is_empty() {
        return Ok(Rangement::default());
    }
    let cible = dossier_de_rangement(dossier);
    fs::create_dir_all(&cible).map_err(|e| format!("le dossier de rangement n'a pas pu être créé : {e}"))?;
    let mut bilan = Rangement {
        dossier: cible.display().to_string(),
        ..Rangement::default()
    };

    // Les entrées de démarrage d'abord : notées, puis retirées. Sans note écrite, aucune n'est retirée.
    match a_reprendre {
        Some(entrees) => ranger_le_demarrage(dossier, registre, &entrees, &cible, &mut bilan)?,
        None => retirer_le_demarrage(registre, &apercu.restes, &cible, &mut bilan)?,
    }

    for nom in &restes.dans_le_dossier {
        let de = dossier.racine().join(nom);
        if fs::symlink_metadata(&de).is_err() {
            continue;
        }
        noter_deplacement(&mut bilan, &de, &cible.join(nom));
    }
    for (rang, de) in restes.ailleurs.iter().enumerate() {
        if fs::symlink_metadata(de).is_err() {
            continue;
        }
        let nom = de
            .file_name()
            .map_or_else(|| "reste".to_owned(), |n| n.to_string_lossy().into_owned());
        noter_deplacement(
            &mut bilan,
            de,
            &cible.join("ailleurs").join(format!("{}-{nom}", rang + 1)),
        );
    }

    let note = serde_json::to_string_pretty(&bilan)
        .map_err(|e| e.to_string())
        .and_then(|note| {
            crate::donnees::ecrire_entier(&cible.join(NOTE), note.as_bytes()).map_err(|e| e.to_string())
        });
    journal::consigner(
        dossier,
        "ancienne version",
        &format!(
            "{} reste(s) rangé(s), {} non rangé(s), dans {}",
            bilan.ranges.len(),
            bilan.non_ranges.len(),
            bilan.dossier
        ),
    );
    for ligne in &bilan.non_ranges {
        journal::consigner(dossier, "ancienne version", &format!("non rangé : {ligne}"));
    }
    // Tout est déjà déplacé : le rangement est fait. Sans la note, c'est le journal qui garde la liste.
    if let Err(e) = note {
        let manque = format!("la note {NOTE} n'a pas pu être écrite dans le dossier de rangement : {e}");
        journal::consigner(dossier, "ancienne version", &manque);
        for ligne in &bilan.ranges {
            journal::consigner(dossier, "ancienne version", &format!("rangé : {ligne}"));
        }
        bilan.non_ranges.push(manque);
    }
    Ok(bilan)
}

fn noter_deplacement(bilan: &mut Rangement, de: &Path, vers: &Path) {
    match deplacer(de, vers) {
        Ok(()) => bilan.ranges.push(de.display().to_string()),
        Err(e) => bilan.non_ranges.push(format!("{} : {e}", de.display())),
    }
}

/// Le registre et la liste des processus, sous Windows.
#[cfg(windows)]
pub mod windows {
    use std::io;
    use std::path::PathBuf;

    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE, RegType};
    use winreg::{RegKey, RegValue};

    use crate::demarrage::{CLE_APPROUVES, CLE_RUN};

    /// La commande de l'entrée `nom` sous la clé `cle_run` de HKCU ; rien si elle n'existe pas.
    pub fn lire_demarrage(cle_run: &str, nom: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(cle_run)
            .ok()
            .and_then(|cle| cle.get_value::<String, _>(nom).ok())
    }

    /// Retire l'entrée `nom` sous `cle_run`, puis la note que Windows a pu poser dans `StartupApproved` ; si l'entrée
    /// ne part pas, sa note reste aussi.
    ///
    /// # Errors
    /// L'erreur du registre ; une entrée déjà absente n'en est pas une.
    pub fn retirer_demarrage(cle_run: &str, nom: &str) -> io::Result<()> {
        if cle_run == CLE_RUN {
            return super::retirer_entree(&CLES, nom).map_err(io::Error::other);
        }
        // La note de « Applications de démarrage » n'existe que sous la vraie clé `Run`.
        retirer_valeur(cle_run, nom)
    }

    /// Retire une valeur ; sans effet si elle, ou sa clé, n'existe pas.
    fn retirer_valeur(cle: &str, nom: &str) -> io::Result<()> {
        let retiree = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(cle, KEY_SET_VALUE)
            .and_then(|cle| cle.delete_value(nom));
        s_il_existe(retiree).map(|_| ())
    }

    /// Une clé ou une valeur absente n'est pas une erreur.
    fn s_il_existe<T>(lu: io::Result<T>) -> io::Result<Option<T>> {
        match lu {
            Ok(lu) => Ok(Some(lu)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Les deux clés de HKCU où se trouvent les entrées de démarrage et leur état.
    pub(crate) struct Cles<'a> {
        pub run: &'a str,
        pub approuves: &'a str,
    }

    /// Celles que lit Windows.
    pub(crate) const CLES: Cles<'static> = Cles {
        run: CLE_RUN,
        approuves: CLE_APPROUVES,
    };

    impl super::Registre for Cles<'_> {
        fn commande(&self, nom: &str) -> io::Result<Option<String>> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            s_il_existe(hkcu.open_subkey(self.run).and_then(|cle| cle.get_value(nom)))
        }

        fn etat(&self, nom: &str) -> io::Result<Option<Vec<u8>>> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let lu = s_il_existe(
                hkcu.open_subkey(self.approuves)
                    .and_then(|cle| cle.get_raw_value(nom)),
            )?;
            Ok(lu.map(|valeur| valeur.bytes.to_vec()))
        }

        fn poser_commande(&self, nom: &str, commande: Option<&str>) -> io::Result<()> {
            let Some(commande) = commande else {
                return retirer_valeur(self.run, nom);
            };
            let (cle, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.run)?;
            cle.set_value(nom, &commande)
        }

        fn poser_etat(&self, nom: &str, etat: Option<&[u8]>) -> io::Result<()> {
            let Some(etat) = etat else {
                return retirer_valeur(self.approuves, nom);
            };
            let (cle, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.approuves)?;
            let valeur = RegValue {
                vtype: RegType::REG_BINARY,
                bytes: etat.into(),
            };
            cle.set_raw_value(nom, &valeur)
        }
    }

    /// Les exes des processus qui tournent sous ce compte et dont Windows donne le chemin, sauf celui-ci.
    #[allow(unsafe_code)]
    pub fn processus() -> Vec<PathBuf> {
        use ::windows::Win32::Foundation::CloseHandle;
        use ::windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        };
        use ::windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        };
        use ::windows::core::PWSTR;

        let moi = std::process::id();
        let mut exes = Vec::new();
        // SAFETY : l'instantané et chaque handle de processus ne servent que dans ce bloc, puis sont fermés ;
        // `entree` et `tampon` sont des variables locales de la bonne taille, dont la taille est donnée à Windows.
        unsafe {
            let Ok(instantane) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return exes;
            };
            let mut entree = PROCESSENTRY32W {
                dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
                ..PROCESSENTRY32W::default()
            };
            let mut suite = Process32FirstW(instantane, &raw mut entree).is_ok();
            while suite {
                let pid = entree.th32ProcessID;
                if pid != moi
                    && let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                {
                    let mut tampon = [0u16; 1024];
                    let mut longueur = u32::try_from(tampon.len()).unwrap_or(0);
                    if QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        PWSTR(tampon.as_mut_ptr()),
                        &raw mut longueur,
                    )
                    .is_ok()
                        && let Some(chemin) = tampon.get(..longueur as usize)
                    {
                        exes.push(PathBuf::from(String::from_utf16_lossy(chemin)));
                    }
                    let _ = CloseHandle(handle);
                }
                suite = Process32NextW(instantane, &raw mut entree).is_ok();
            }
            let _ = CloseHandle(instantane);
        }
        exes
    }
}

#[cfg(windows)]
use self::windows as systeme;

/// Hors de Windows (tests) : ni registre ni processus.
#[cfg(not(windows))]
mod systeme {
    use std::io;
    use std::path::PathBuf;

    pub(crate) struct Cles;

    pub(crate) const CLES: Cles = Cles;

    impl super::Registre for Cles {
        fn commande(&self, _nom: &str) -> io::Result<Option<String>> {
            Ok(None)
        }

        fn etat(&self, _nom: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }

        fn poser_commande(&self, _nom: &str, _commande: Option<&str>) -> io::Result<()> {
            Ok(())
        }

        fn poser_etat(&self, _nom: &str, _etat: Option<&[u8]>) -> io::Result<()> {
            Ok(())
        }
    }

    pub fn processus() -> Vec<PathBuf> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use demarrage_repris::Memoire;

    /// La copie de repli (autre disque) ne supprime jamais ce qu'elle n'a pas copié : un lien dans le reste fait tout
    /// refuser.
    #[test]
    fn la_copie_de_repli_refuse_un_reste_qui_contient_un_lien() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        let cible = temp.path().join("cible");
        fs::create_dir_all(&de).unwrap();
        fs::create_dir_all(&cible).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        fs::write(cible.join("b.txt"), "b").unwrap();
        let lien = de.join("lien");
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&lien)
            .arg(&cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
        let vers = temp.path().join("rangement");
        assert!(deplacer_en_copiant(&de, &vers).is_err());
        assert!(de.join("a.txt").is_file(), "le reste est encore entier");
        assert!(
            cible.join("b.txt").is_file(),
            "la cible du lien n'est pas touchée"
        );
        assert!(!vers.exists(), "rien n'est copié");
        // Retire la jonction seule, jamais sa cible.
        fs::remove_dir(&lien).unwrap();
    }

    #[test]
    fn la_copie_de_repli_deplace_un_dossier_ordinaire() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        fs::write(de.join("dedans").join("b.txt"), "b").unwrap();
        let vers = temp.path().join("rangement");
        deplacer_en_copiant(&de, &vers).unwrap();
        assert!(!de.exists());
        assert_eq!(fs::read_to_string(vers.join("a.txt")).unwrap(), "a");
        assert_eq!(
            fs::read_to_string(vers.join("dedans").join("b.txt")).unwrap(),
            "b"
        );
    }

    #[test]
    fn une_copie_qui_echoue_laisse_le_reste_entier() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(&de).unwrap();
        fs::write(de.join("a.txt"), "a").unwrap();
        // Un fichier à la place du dossier de destination : la copie ne peut pas commencer.
        let vers = temp.path().join("rangement");
        fs::write(&vers, "un fichier").unwrap();
        assert!(deplacer_en_copiant(&de, &vers).is_err());
        assert!(de.join("a.txt").is_file());
        assert_eq!(
            fs::read_to_string(&vers).unwrap(),
            "un fichier",
            "la destination n'est pas touchée"
        );
    }

    /// Le vrai cas : un reste sur un autre disque que le dossier de rangement. Il faut un second lecteur : à lancer à la
    /// main (`cargo test --all-features rangement_d_un_disque_a_l_autre -- --ignored`).
    #[test]
    #[ignore = "demande un second disque (D:\\) sur le poste"]
    fn rangement_d_un_disque_a_l_autre() {
        assert!(Path::new("D:\\").exists(), "pas de second disque D:\\");
        let ici = tempfile::tempdir().unwrap();
        let la = tempfile::tempdir_in("D:\\").unwrap();
        let de = la.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("dedans").join("a.txt"), "a").unwrap();
        fs::create_dir_all(ici.path().join("rangement")).unwrap();
        let vers = ici.path().join("rangement").join("reste");
        // Le renommage seul échoue bien pour cette raison.
        let refus = fs::rename(&de, vers.with_file_name("essai")).unwrap_err();
        assert!(est_un_autre_disque(&refus), "{refus:?}");
        deplacer(&de, &vers).unwrap();
        assert!(!de.exists());
        assert_eq!(
            fs::read_to_string(vers.join("dedans").join("a.txt")).unwrap(),
            "a"
        );
    }

    #[test]
    fn seul_un_changement_de_disque_est_reconnu() {
        assert!(est_un_autre_disque(&io::Error::from_raw_os_error(AUTRE_DISQUE)));
        // « Accès refusé » et « fichier utilisé par un autre processus » ne le sont pas.
        assert!(!est_un_autre_disque(&io::Error::from_raw_os_error(5)));
        assert!(!est_un_autre_disque(&io::Error::from_raw_os_error(32)));
    }

    /// Un renommage refusé pour une autre raison qu'un changement de disque (fichier ouvert, destination prise) ne
    /// doit rien supprimer : le reste est dit « non rangé », et il est encore là, entier.
    #[test]
    fn un_renommage_refuse_ne_supprime_rien() {
        let temp = tempfile::tempdir().unwrap();
        let de = temp.path().join("reste");
        fs::create_dir_all(de.join("dedans")).unwrap();
        fs::write(de.join("dedans").join("a.txt"), "a").unwrap();
        let vers = temp.path().join("rangement");
        fs::create_dir_all(&vers).unwrap();
        fs::write(vers.join("deja.txt"), "d").unwrap();
        assert!(deplacer(&de, &vers).is_err());
        assert!(
            de.join("dedans").join("a.txt").is_file(),
            "le reste est encore entier"
        );
        assert!(vers.join("deja.txt").is_file());
    }

    fn dossier_repris() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let racine = dossier.racine().to_path_buf();
        reprise::une_fois(&dossier, &racine, |_, _, _| {}).unwrap();
        (temp, dossier)
    }

    fn restes_de(dossier: &Dossier, ailleurs: &Path) -> Restes {
        fs::write(dossier.racine().join("Aria-Essai.exe"), b"ancien exe").unwrap();
        fs::write(dossier.racine().join("config.json"), "{}").unwrap();
        fs::create_dir_all(dossier.racine().join("certificats").join("acme")).unwrap();
        fs::write(
            dossier.racine().join("certificats").join("acme").join("c.key"),
            "pem",
        )
        .unwrap();
        fs::create_dir_all(ailleurs).unwrap();
        fs::write(ailleurs.join("instance.json"), "{}").unwrap();
        Restes {
            dans_le_dossier: vec![
                "Aria-Essai.exe".to_owned(),
                "config.json".to_owned(),
                "certificats".to_owned(),
                "absent.txt".to_owned(),
            ],
            ailleurs: vec![ailleurs.to_path_buf()],
            demarrage: Vec::new(),
        }
    }

    /// La note s'écrit en dernier, tout est déjà déplacé : si elle ne s'écrit pas, le bilan dit quand même ce qui est
    /// rangé, et le journal en garde la liste. Ici, un dossier rangé porte le nom de la note.
    #[test]
    fn une_note_qui_ne_s_ecrit_pas_se_dit_avec_ce_qui_est_range() {
        let (_t, dossier) = dossier_repris();
        let (config, homonyme) = (dossier.racine().join("config.json"), dossier.racine().join(NOTE));
        fs::write(&config, "{}").unwrap();
        fs::create_dir(&homonyme).unwrap();
        let restes = Restes {
            dans_le_dossier: vec!["config.json".to_owned(), NOTE.to_owned()],
            ..Restes::default()
        };
        let bilan = ranger(&dossier, &restes).unwrap();
        assert!(!config.exists() && !homonyme.exists(), "tout est déplacé");
        assert_eq!(
            bilan.ranges,
            [config.display().to_string(), homonyme.display().to_string()]
        );
        assert_eq!(bilan.non_ranges.len(), 1, "{bilan:?}");
        assert!(
            bilan.non_ranges[0].starts_with("la note rangement.json n'a pas pu être écrite"),
            "{bilan:?}"
        );
        let journal: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
        assert!(
            journal.contains(&format!(
                "2 reste(s) rangé(s), 0 non rangé(s), dans {}",
                bilan.dossier
            )),
            "{journal:?}"
        );
        for ligne in &bilan.ranges {
            assert!(journal.contains(&format!("rangé : {ligne}")), "{journal:?}");
        }
    }

    #[test]
    fn un_nom_qui_sort_du_dossier_ou_que_le_socle_gere_est_refuse() {
        let (_t, dossier) = dossier_repris();
        for nom in [
            "",
            "..",
            r"..\x",
            "a/b",
            "C:x",
            "programme.",
            "Reglages.json",
            "secrets",
            "SAUVEGARDES",
        ] {
            let restes = Restes {
                dans_le_dossier: vec![nom.to_owned()],
                ..Restes::default()
            };
            assert!(
                restes.verifier(&dossier).is_err(),
                "{nom:?} aurait dû être refusé"
            );
        }
        let bon = Restes {
            dans_le_dossier: vec!["config.json".to_owned(), "Aria-Essai.exe".to_owned()],
            ..Restes::default()
        };
        assert!(bon.verifier(&dossier).is_ok());
    }

    #[test]
    fn un_chemin_ailleurs_ne_touche_pas_au_dossier_de_donnees() {
        let (temp, dossier) = dossier_repris();
        let refuses = [
            PathBuf::from("relatif"),
            dossier.racine().to_path_buf(),
            dossier.racine().join("data"),
            temp.path().to_path_buf(),
        ];
        for chemin in refuses {
            let restes = Restes {
                ailleurs: vec![chemin.clone()],
                ..Restes::default()
            };
            assert!(
                restes.verifier(&dossier).is_err(),
                "{} aurait dû être refusé",
                chemin.display()
            );
        }
        let racine_du_disque = dossier.racine().ancestors().last().unwrap().to_path_buf();
        let restes = Restes {
            ailleurs: vec![racine_du_disque],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_err());
    }

    #[test]
    fn l_entree_de_demarrage_de_l_appli_elle_meme_est_refusee() {
        let (_t, dossier) = dossier_repris();
        let restes = Restes {
            demarrage: vec![demarrage::nom_valeur().to_lowercase()],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_err());
        let restes = Restes {
            demarrage: vec!["AriaEssaiAncien".to_owned()],
            ..Restes::default()
        };
        assert!(restes.verifier(&dossier).is_ok());
    }

    #[test]
    fn l_apercu_liste_ce_qui_reste_avec_sa_taille() {
        let (temp, dossier) = dossier_repris();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let apercu = apercu_avec(&dossier, &restes, &Memoire::default(), &[], false);
        assert!(apercu.reprise_faite);
        assert!(apercu.en_cours.is_empty());
        let resume: Vec<(Genre, u64)> = apercu.restes.iter().map(|r| (r.genre, r.taille)).collect();
        assert_eq!(
            resume,
            vec![
                (Genre::Fichier, 10),
                (Genre::Fichier, 2),
                (Genre::Dossier, 3),
                (Genre::Dossier, 2),
            ]
        );
    }

    #[test]
    fn le_rangement_n_est_propose_qu_une_fois() {
        let (temp, dossier) = dossier_repris();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let avant = apercu_avec(&dossier, &restes, &Memoire::default(), &[], false);
        assert!(!avant.proposee);
        noter_proposee(&dossier).unwrap();
        let apres = apercu_avec(&dossier, &restes, &Memoire::default(), &[], false);
        assert!(apres.proposee);
        // Le témoin ne fait pas partie des restes, et ne change rien à ce qui se range.
        assert_eq!(apres.restes, avant.restes);
    }

    #[test]
    fn un_processus_lance_depuis_un_reste_est_vu() {
        let (temp, dossier) = dossier_repris();
        let ailleurs = temp.path().join("AriaEssai");
        let restes = restes_de(&dossier, &ailleurs);
        let processus = vec![
            dossier.racine().join("ARIA-ESSAI.EXE"),
            ailleurs.join("moteur").join("serveur.exe"),
            dossier.programme().join("Aria-Essai.exe"),
            temp.path().join("AriaEssaiAutre").join("x.exe"),
        ];
        let apercu = apercu_avec(&dossier, &restes, &Memoire::default(), &processus, false);
        assert_eq!(apercu.en_cours.len(), 2);
        let refus = ranger_avec(&dossier, &restes, &Memoire::default(), &processus, false).unwrap_err();
        assert!(refus.contains("tourne encore"), "{refus}");
        assert!(
            dossier.racine().join("Aria-Essai.exe").is_file(),
            "rien n'est rangé"
        );
    }

    #[test]
    fn rien_ne_se_range_avant_la_reprise() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let restes = restes_de(&dossier, &temp.path().join("AriaEssai"));
        let refus = ranger_avec(&dossier, &restes, &Memoire::default(), &[], false).unwrap_err();
        assert!(refus.contains("reprise"), "{refus}");
        assert!(dossier.racine().join("config.json").is_file());
    }

    #[test]
    fn ranger_deplace_tout_dans_les_sauvegardes_sans_rien_supprimer() {
        let (temp, dossier) = dossier_repris();
        let ailleurs = temp.path().join("AriaEssai");
        let restes = restes_de(&dossier, &ailleurs);
        let bilan = ranger_avec(&dossier, &restes, &Memoire::default(), &[], false).unwrap();
        assert!(bilan.non_ranges.is_empty(), "{:?}", bilan.non_ranges);
        assert_eq!(bilan.ranges.len(), 4);
        let cible = PathBuf::from(&bilan.dossier);
        assert!(cible.starts_with(dossier.sauvegardes()));
        assert!(cible.file_name().unwrap().to_string_lossy().starts_with(PREFIXE));
        // Plus rien à l'ancienne place…
        assert!(!dossier.racine().join("Aria-Essai.exe").exists());
        assert!(!dossier.racine().join("certificats").exists());
        assert!(!ailleurs.exists());
        // … et tout dans le dossier de rangement, contenu compris.
        assert_eq!(fs::read(cible.join("Aria-Essai.exe")).unwrap(), b"ancien exe");
        assert_eq!(
            fs::read_to_string(cible.join("certificats").join("acme").join("c.key")).unwrap(),
            "pem"
        );
        assert!(
            cible
                .join("ailleurs")
                .join("1-AriaEssai")
                .join("instance.json")
                .is_file()
        );
        // Ce que le socle gère n'a pas bougé.
        assert!(dossier.sauvegardes().join(reprise::TEMOIN).is_file());
        // Le bilan est noté dans le dossier de rangement et au journal.
        let note: Rangement = serde_json::from_str(&fs::read_to_string(cible.join(NOTE)).unwrap()).unwrap();
        assert_eq!(note, bilan);
        assert!(
            journal::lire(&dossier)
                .iter()
                .any(|o| o.genre == "ancienne version")
        );
        // Une seconde fois : plus rien à ranger, aucun dossier créé, rien de touché.
        let encore = ranger_avec(&dossier, &restes, &Memoire::default(), &[], false).unwrap();
        assert_eq!(encore, Rangement::default());
        assert!(cible.join("Aria-Essai.exe").is_file());
    }

    /// La reprise du démarrage avec Windows, sur un registre en mémoire qui sait tomber en panne à chaque écriture.
    mod demarrage_repris {
        use super::*;
        use std::cell::{Cell, RefCell};
        use std::collections::BTreeMap;

        /// L'entrée de l'ancienne version : un autre nom que celui de l'appli, « Aria-Essai » dans les essais.
        const ANCIEN: &str = "Aria Essai";
        /// Ce que Windows note d'une entrée désactivée : un premier octet impair, puis la date.
        const DESACTIVEE: [u8; 12] = [3, 0, 0, 0, 0x5a, 0x10, 0x9f, 0x2c, 0x41, 0x77, 0xdb, 0x01];

        /// Ce qui arrive à une écriture.
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Panne {
            /// Refusée ; les suivantes passent.
            Refus,
            /// Refusée, et toutes les suivantes aussi.
            RefusDesormais,
            /// Acceptée, mais rien n'est écrit.
            Perte,
            /// Le PC s'éteint juste avant.
            Coupure,
        }

        #[derive(Default)]
        pub(super) struct Memoire {
            run: RefCell<BTreeMap<String, String>>,
            etats: RefCell<BTreeMap<String, Vec<u8>>>,
            ecritures: Cell<usize>,
            panne: Cell<Option<(usize, Panne)>>,
            illisible: Cell<bool>,
        }

        impl Memoire {
            fn avec(entrees: &[(&str, &str, Option<&[u8]>)]) -> Self {
                let memoire = Self::default();
                for (nom, commande, etat) in entrees {
                    memoire
                        .run
                        .borrow_mut()
                        .insert((*nom).to_owned(), (*commande).to_owned());
                    if let Some(etat) = etat {
                        memoire
                            .etats
                            .borrow_mut()
                            .insert((*nom).to_owned(), etat.to_vec());
                    }
                }
                memoire
            }

            /// La panne prévue arrive-t-elle à cette écriture ? Vrai si elle passe.
            fn passe(&self) -> io::Result<bool> {
                let rang = self.ecritures.replace(self.ecritures.get() + 1);
                let refus = || Err(io::Error::from(io::ErrorKind::PermissionDenied));
                match self.panne.get() {
                    Some((n, Panne::Refus)) if n == rang => refus(),
                    Some((n, Panne::RefusDesormais)) if n <= rang => refus(),
                    Some((n, Panne::Perte)) if n == rang => Ok(false),
                    Some((n, Panne::Coupure)) if n == rang => panic!("coupure"),
                    _ => Ok(true),
                }
            }

            fn lire<T: Clone>(&self, ou: &RefCell<BTreeMap<String, T>>, nom: &str) -> io::Result<Option<T>> {
                if self.illisible.get() {
                    return Err(io::Error::from(io::ErrorKind::PermissionDenied));
                }
                Ok(ou.borrow().get(nom).cloned())
            }

            fn poser<T>(
                &self,
                ou: &RefCell<BTreeMap<String, T>>,
                nom: &str,
                valeur: Option<T>,
            ) -> io::Result<()> {
                if self.passe()? {
                    match valeur {
                        Some(valeur) => ou.borrow_mut().insert(nom.to_owned(), valeur),
                        None => ou.borrow_mut().remove(nom),
                    };
                }
                Ok(())
            }

            fn noms(&self) -> Vec<String> {
                self.run.borrow().keys().cloned().collect()
            }
        }

        impl Registre for Memoire {
            fn commande(&self, nom: &str) -> io::Result<Option<String>> {
                self.lire(&self.run, nom)
            }

            fn etat(&self, nom: &str) -> io::Result<Option<Vec<u8>>> {
                self.lire(&self.etats, nom)
            }

            fn poser_commande(&self, nom: &str, commande: Option<&str>) -> io::Result<()> {
                self.poser(&self.run, nom, commande.map(str::to_owned))
            }

            fn poser_etat(&self, nom: &str, etat: Option<&[u8]>) -> io::Result<()> {
                self.poser(&self.etats, nom, etat.map(<[u8]>::to_vec))
            }
        }

        fn installe(dossier: &Dossier) -> PathBuf {
            dossier.programme().join(installation::nom_exe())
        }

        /// La commande qu'écrivait l'ancienne version, installée à la même place que la nouvelle.
        fn ancienne_commande(dossier: &Dossier) -> String {
            format!("\"{}\" -tray", installe(dossier).display())
        }

        fn restes_du_demarrage(noms: &[&str]) -> Restes {
            Restes {
                demarrage: noms.iter().map(|nom| (*nom).to_owned()).collect(),
                ..Restes::default()
            }
        }

        fn ranger_ici(dossier: &Dossier, noms: &[&str], registre: &Memoire) -> Result<Rangement, String> {
            let restes = restes_du_demarrage(noms);
            ranger_avec(dossier, &restes, registre, &[], true)
        }

        fn note(bilan: &Rangement) -> serde_json::Value {
            let texte = fs::read_to_string(Path::new(&bilan.dossier).join(NOTE_DEMARRAGE)).unwrap();
            serde_json::from_str(&texte).unwrap()
        }

        #[test]
        fn une_entree_qui_lance_l_exe_installe_passe_au_nom_de_l_appli() {
            let (_t, dossier) = dossier_repris();
            let commande = ancienne_commande(&dossier);
            let registre = Memoire::avec(&[(ANCIEN, &commande, None), ("Autre", "autre.exe", None)]);
            let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
            assert_eq!(registre.noms(), ["Aria-Essai", "Autre"]);
            assert_eq!(
                registre.commande("Aria-Essai").unwrap(),
                Some(demarrage::commande_pour(&installe(&dossier))),
                "la commande de l'appli, pas celle de l'ancienne version"
            );
            assert!(registre.etats.borrow().is_empty(), "jamais désactivée");
            assert!(bilan.non_ranges.is_empty(), "{bilan:?}");
            assert_eq!(
                bilan.ranges,
                [
                    "démarrage avec Windows « Aria Essai » repris au nom de l'appli (« Aria-Essai »), toujours activé"
                ]
            );
            assert_eq!(
                note(&bilan),
                serde_json::json!([{ "nom": ANCIEN, "commande": commande, "repriseSous": "Aria-Essai" }])
            );
            let lignes: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
            assert!(lignes.contains(&bilan.ranges[0]), "{lignes:?}");
        }

        #[test]
        fn une_entree_desactivee_dans_windows_le_reste() {
            let (_t, dossier) = dossier_repris();
            let commande = ancienne_commande(&dossier);
            let registre = Memoire::avec(&[(ANCIEN, &commande, Some(&DESACTIVEE))]);
            let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
            assert_eq!(registre.noms(), ["Aria-Essai"]);
            assert_eq!(registre.etat("Aria-Essai").unwrap(), Some(DESACTIVEE.to_vec()));
            assert_eq!(registre.etat(ANCIEN).unwrap(), None);
            assert!(bilan.ranges[0].ends_with("toujours désactivé"), "{bilan:?}");
            // De quoi la remettre comme elle était, dans la forme d'un fichier `.reg`.
            assert_eq!(note(&bilan)[0]["etat"], "03,00,00,00,5a,10,9f,2c,41,77,db,01");
        }

        /// L'utilisateur a désactivé un jour l'entrée de l'appli, qui a été retirée depuis : Windows garde sa note.
        #[test]
        fn une_note_perimee_au_nom_de_l_appli_ne_desactive_pas_l_entree_reprise() {
            let (_t, dossier) = dossier_repris();
            let registre = Memoire::avec(&[(ANCIEN, &ancienne_commande(&dossier), None)]);
            registre
                .etats
                .borrow_mut()
                .insert("Aria-Essai".to_owned(), DESACTIVEE.to_vec());
            ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
            assert_eq!(registre.noms(), ["Aria-Essai"]);
            assert!(registre.etats.borrow().is_empty());
        }

        #[test]
        fn l_entree_de_l_appli_l_emporte_sur_l_ancienne() {
            let (_t, dossier) = dossier_repris();
            let ancienne = ancienne_commande(&dossier);
            let sienne = demarrage::commande_pour(&installe(&dossier));
            let registre = Memoire::avec(&[
                (ANCIEN, &ancienne, None),
                ("Aria-Essai", &sienne, Some(&DESACTIVEE)),
            ]);
            let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
            assert_eq!(registre.noms(), ["Aria-Essai"]);
            assert_eq!(registre.commande("Aria-Essai").unwrap(), Some(sienne));
            assert_eq!(registre.etat("Aria-Essai").unwrap(), Some(DESACTIVEE.to_vec()));
            assert_eq!(
                bilan.ranges,
                [format!("démarrage avec Windows « {ANCIEN} » ({ancienne})")],
                "l'ancienne est retirée, comme sans l'option"
            );
        }

        #[test]
        fn une_entree_qui_lance_l_ancien_exe_est_retiree() {
            let (_t, dossier) = dossier_repris();
            let ancien_exe = dossier.racine().join(installation::nom_exe());
            let commande = demarrage::commande_pour(&ancien_exe);
            let registre = Memoire::avec(&[(ANCIEN, &commande, None)]);
            let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
            assert!(registre.noms().is_empty(), "{:?}", registre.noms());
            assert!(note(&bilan)[0].get("repriseSous").is_none());
        }

        /// Deux anciens noms pour le même exe : celui qui démarrait compte, l'autre part.
        #[test]
        fn de_deux_entrees_celle_qui_demarrait_est_reprise() {
            let (_t, dossier) = dossier_repris();
            let commande = ancienne_commande(&dossier);
            let registre = Memoire::avec(&[
                ("Aria Essai 1", &commande, Some(&DESACTIVEE)),
                ("Aria Essai 2", &commande, None),
            ]);
            let bilan = ranger_ici(&dossier, &["Aria Essai 1", "Aria Essai 2"], &registre).unwrap();
            assert_eq!(registre.noms(), ["Aria-Essai"]);
            assert_eq!(
                registre.etat("Aria-Essai").unwrap(),
                None,
                "elle démarre toujours"
            );
            assert_eq!(bilan.ranges.len(), 2, "{bilan:?}");
        }

        #[test]
        fn l_apercu_dit_repris_seulement_avec_l_option() {
            let (_t, dossier) = dossier_repris();
            let commande = ancienne_commande(&dossier);
            let registre = Memoire::avec(&[(ANCIEN, &commande, None), ("Aria Ancien", "ancien.exe", None)]);
            let restes = restes_du_demarrage(&[ANCIEN, "Aria Ancien"]);
            let apercu = apercu_avec(&dossier, &restes, &registre, &[], true);
            let details: Vec<&str> = apercu.restes.iter().map(|r| r.detail.as_str()).collect();
            assert_eq!(
                details,
                [
                    format!("{commande}, repris au nom de l'appli").as_str(),
                    "ancien.exe"
                ]
            );
        }

        /// Windows lance-t-il l'exe installé au démarrage ? L'entrée qui garde le choix de l'utilisateur doit être là.
        fn demarre(registre: &Memoire, dossier: &Dossier) -> bool {
            let exe = installe(dossier);
            let etats = registre.etats.borrow();
            let actives: Vec<bool> = registre
                .run
                .borrow()
                .iter()
                .filter(|(_, commande)| demarrage::lance(commande, &exe))
                .map(|(nom, commande)| {
                    demarrage::est_actif(Some(commande), etats.get(nom).map(Vec::as_slice))
                })
                .collect();
            assert!(!actives.is_empty(), "le choix de l'utilisateur est perdu");
            actives.contains(&true)
        }

        /// Une écriture refusée, ou le PC qui s'éteint, à chaque étape : le démarrage choisi n'est ni perdu ni changé,
        /// et le rangement suivant finit le travail.
        #[test]
        fn aucune_panne_ne_perd_ni_ne_change_le_demarrage_choisi() {
            for etat in [None, Some(&DESACTIVEE[..])] {
                for panne in [Panne::Refus, Panne::RefusDesormais, Panne::Coupure] {
                    for rang in 0..4 {
                        let cas = format!("{panne:?} à l'écriture {rang}, état {etat:?}");
                        let (_t, dossier) = dossier_repris();
                        let registre = Memoire::avec(&[(ANCIEN, &ancienne_commande(&dossier), etat)]);
                        registre.panne.set(Some((rang, panne)));
                        let bilan = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            ranger_ici(&dossier, &[ANCIEN], &registre).unwrap()
                        }));
                        assert_eq!(bilan.is_err(), panne == Panne::Coupure, "{cas}");
                        if let Ok(bilan) = bilan {
                            assert_eq!(bilan.non_ranges.len(), 1, "{cas} : la panne se dit, {bilan:?}");
                        }
                        assert_eq!(demarre(&registre, &dossier), etat.is_none(), "{cas}");

                        registre.panne.set(None);
                        ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
                        assert_eq!(registre.noms(), ["Aria-Essai"], "{cas}");
                        assert_eq!(demarre(&registre, &dossier), etat.is_none(), "{cas}");
                    }
                }
            }
        }

        /// L'ancienne entrée partie, il peut rester la note que Windows en gardait : le bilan ne les confond pas.
        #[test]
        fn le_bilan_dit_ce_qui_reste_de_l_ancienne_entree() {
            for (rang, attendu) in [
                (2, "l'ancienne entrée n'a pas pu être retirée"),
                (3, "l'ancienne entrée est retirée, mais pas la note"),
            ] {
                let (_t, dossier) = dossier_repris();
                let registre = Memoire::avec(&[(ANCIEN, &ancienne_commande(&dossier), Some(&DESACTIVEE))]);
                registre.panne.set(Some((rang, Panne::Refus)));
                let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
                assert_eq!(registre.commande(ANCIEN).unwrap().is_some(), rang == 2);
                assert!(bilan.non_ranges[0].contains(attendu), "{bilan:?}");
            }
        }

        /// Une écriture que le registre accepte sans la garder ne se voit qu'à la relecture.
        #[test]
        fn une_entree_relue_autrement_est_defaite_et_l_ancienne_reste() {
            for rang in 0..2 {
                let (_t, dossier) = dossier_repris();
                let commande = ancienne_commande(&dossier);
                let registre = Memoire::avec(&[(ANCIEN, &commande, Some(&DESACTIVEE))]);
                registre.panne.set(Some((rang, Panne::Perte)));
                let bilan = ranger_ici(&dossier, &[ANCIEN], &registre).unwrap();
                assert_eq!(registre.noms(), [ANCIEN], "écriture {rang}");
                assert_eq!(registre.etat(ANCIEN).unwrap(), Some(DESACTIVEE.to_vec()));
                assert_eq!(registre.etat("Aria-Essai").unwrap(), None, "rien ne traîne");
                assert!(
                    bilan.non_ranges[0].contains("l'entrée reste telle quelle"),
                    "{bilan:?}"
                );
            }
        }

        /// Sans l'option non plus, une entrée désactivée qui n'a pas pu partir ne doit pas se mettre à démarrer.
        #[test]
        fn sans_l_option_une_entree_qui_reste_garde_son_etat() {
            let (_t, dossier) = dossier_repris();
            let registre = Memoire::avec(&[(ANCIEN, &ancienne_commande(&dossier), Some(&DESACTIVEE))]);
            registre.panne.set(Some((0, Panne::Refus)));
            let restes = restes_du_demarrage(&[ANCIEN]);
            let bilan = ranger_avec(&dossier, &restes, &registre, &[], false).unwrap();
            assert_eq!(registre.noms(), [ANCIEN]);
            assert_eq!(registre.etat(ANCIEN).unwrap(), Some(DESACTIVEE.to_vec()));
            assert_eq!(bilan.non_ranges.len(), 1, "{bilan:?}");
        }

        #[test]
        fn des_entrees_qui_ne_se_lisent_pas_arretent_le_rangement() {
            let (_t, dossier) = dossier_repris();
            fs::write(dossier.racine().join("config.json"), "{}").unwrap();
            let registre = Memoire::avec(&[(ANCIEN, &ancienne_commande(&dossier), None)]);
            registre.illisible.set(true);
            let restes = Restes {
                dans_le_dossier: vec!["config.json".to_owned()],
                ..restes_du_demarrage(&[ANCIEN])
            };
            let refus = ranger_avec(&dossier, &restes, &registre, &[], true).unwrap_err();
            assert!(refus.contains("démarrage"), "{refus}");
            assert!(dossier.racine().join("config.json").is_file(), "rien n'est rangé");
        }

        /// Sans icône ni case pour le couper, ou quand le démarrage de l'appli est une tâche planifiée, l'entrée ne se
        /// reprend pas : elle est retirée, comme sans l'option.
        #[test]
        fn seule_une_appli_en_arriere_plan_et_sans_droits_reprend_le_demarrage() {
            let dossier = Dossier::a("donnees");
            assert!(demarrage_se_reprend(true, &dossier));
            assert!(!demarrage_se_reprend(false, &dossier));
            let elevee = dossier.avec_programme_reserve("programme");
            assert!(!demarrage_se_reprend(true, &elevee));
        }
    }

    #[cfg(windows)]
    mod registre {
        use super::*;
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        /// Une clé à part sous HKCU, jamais celle que lit Windows ; effacée à la fin du test.
        struct CleDeTest(String);

        impl CleDeTest {
            /// Les entrées de cette clé, sans état noté.
            fn entrees(&self) -> super::super::windows::Cles<'_> {
                super::super::windows::Cles {
                    run: &self.0,
                    approuves: r"Software\Aria-Essais-sans-cle",
                }
            }
        }

        impl Drop for CleDeTest {
            fn drop(&mut self) {
                let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
            }
        }

        #[test]
        fn l_entree_de_demarrage_est_notee_puis_retiree() {
            let cle = CleDeTest(format!(r"Software\Aria-Essais-{}-ancienne", std::process::id()));
            let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&cle.0).unwrap();
            let commande = r#""C:\Ancien\AriaEssai.exe" -tray"#;
            run.set_value("AriaEssaiAncien", &commande).unwrap();
            run.set_value("AutreProgramme", &"autre.exe").unwrap();

            let (_t, dossier) = dossier_repris();
            let restes = Restes {
                demarrage: vec!["AriaEssaiAncien".to_owned()],
                ..Restes::default()
            };
            let cles = cle.entrees();
            let apercu = apercu_avec(&dossier, &restes, &cles, &[], false);
            assert_eq!(apercu.restes.len(), 1);
            assert_eq!(apercu.restes[0].genre, Genre::Demarrage);
            assert_eq!(apercu.restes[0].detail, commande);

            let bilan = ranger_avec(&dossier, &restes, &cles, &[], false).unwrap();
            assert_eq!(bilan.ranges.len(), 1, "{bilan:?}");
            assert!(run.get_raw_value("AriaEssaiAncien").is_err());
            assert!(
                run.get_raw_value("AutreProgramme").is_ok(),
                "seule l'entrée déclarée part"
            );
            let notees: Vec<EntreeDemarrage> = serde_json::from_str(
                &fs::read_to_string(PathBuf::from(&bilan.dossier).join(NOTE_DEMARRAGE)).unwrap(),
            )
            .unwrap();
            assert_eq!(
                notees,
                vec![EntreeDemarrage {
                    nom: "AriaEssaiAncien".to_owned(),
                    commande: commande.to_owned()
                }]
            );
        }

        /// Sans l'option, rien ne change : l'entrée part même si elle lance l'exe installé, et sa note est la même.
        #[test]
        fn sans_l_option_l_entree_qui_lance_l_exe_installe_est_retiree() {
            let cle = CleDeTest(format!(
                r"Software\Aria-Essais-{}-sans-option",
                std::process::id()
            ));
            let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&cle.0).unwrap();
            let (_t, dossier) = dossier_repris();
            let commande = demarrage::commande_pour(&dossier.programme().join(installation::nom_exe()));
            run.set_value("Aria Essai", &commande).unwrap();
            let restes = Restes {
                demarrage: vec!["Aria Essai".to_owned()],
                ..Restes::default()
            };
            let bilan = ranger_avec(&dossier, &restes, &cle.entrees(), &[], false).unwrap();
            assert!(run.get_raw_value("Aria Essai").is_err());
            assert!(run.get_raw_value("Aria-Essai").is_err());
            let entree = EntreeDemarrage {
                nom: "Aria Essai".to_owned(),
                commande,
            };
            assert_eq!(
                fs::read_to_string(PathBuf::from(&bilan.dossier).join(NOTE_DEMARRAGE)).unwrap(),
                serde_json::to_string_pretty(&[entree]).unwrap()
            );
        }

        /// Le vrai registre, sous des clés d'essai : Windows et la case de l'appli lisent l'entrée reprise.
        #[test]
        fn l_entree_reprise_se_relit_dans_le_registre() {
            let cle = CleDeTest(format!(r"Software\Aria-Essais-{}-reprise", std::process::id()));
            let (cle_run, cle_approuves) = (format!(r"{}\Run", cle.0), format!(r"{}\Approuves", cle.0));
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (run, _) = hkcu.create_subkey(&cle_run).unwrap();
            let (approuves, _) = hkcu.create_subkey(&cle_approuves).unwrap();
            let (_t, dossier) = dossier_repris();
            let installe = dossier.programme().join(installation::nom_exe());
            run.set_value("Aria Essai", &format!("\"{}\"", installe.display()))
                .unwrap();
            let desactivee = winreg::RegValue {
                vtype: winreg::enums::RegType::REG_BINARY,
                bytes: vec![3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8].into(),
            };
            approuves.set_raw_value("Aria Essai", &desactivee).unwrap();
            let restes = Restes {
                demarrage: vec!["Aria Essai".to_owned()],
                ..Restes::default()
            };
            let cles = super::super::windows::Cles {
                run: &cle_run,
                approuves: &cle_approuves,
            };
            let bilan = ranger_avec(&dossier, &restes, &cles, &[], true).unwrap();
            assert!(bilan.non_ranges.is_empty(), "{bilan:?}");
            assert_eq!(
                run.get_value::<String, _>("Aria-Essai").unwrap(),
                demarrage::commande_pour(&installe)
            );
            let etat = approuves.get_raw_value("Aria-Essai").unwrap();
            assert_eq!(etat.vtype, winreg::enums::RegType::REG_BINARY);
            assert_eq!(etat.bytes, desactivee.bytes);
            for parti in [
                run.get_raw_value("Aria Essai"),
                approuves.get_raw_value("Aria Essai"),
            ] {
                assert!(parti.is_err(), "l'ancienne entrée part, avec son état");
            }
        }

        #[test]
        fn un_vrai_processus_lance_depuis_un_reste_bloque_le_rangement() {
            let (temp, dossier) = dossier_repris();
            let ailleurs = temp.path().join("AriaEssai");
            let restes = restes_de(&dossier, &ailleurs);
            // Une copie de ping.exe dans le reste « ailleurs », qui tourne quelques secondes.
            let systeme = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
            let exe = ailleurs.join("ping.exe");
            fs::copy(systeme.join("ping.exe"), &exe).unwrap();
            let mut enfant = std::process::Command::new(&exe)
                .args(["-n", "30", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let processus = super::super::windows::processus();
            let refus = ranger_avec(&dossier, &restes, &Memoire::default(), &processus, false);
            let _ = enfant.kill();
            let _ = enfant.wait();
            let refus = refus.unwrap_err();
            assert!(refus.contains("ping.exe"), "{refus}");
            assert!(ailleurs.join("instance.json").is_file(), "rien n'est rangé");
        }

        #[test]
        fn la_liste_des_processus_voit_d_autres_exes() {
            let exes = super::super::windows::processus();
            // Au moins l'Explorateur ou un service du compte : la liste n'est pas vide, et ce sont des exes.
            assert!(!exes.is_empty());
            assert!(exes.iter().all(|e| e.is_absolute()));
        }
    }
}

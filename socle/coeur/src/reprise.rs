//! Reprise des données d'une ancienne version de l'appli (autre dossier, autre format), une seule fois : l'ancien
//! dossier est d'abord copié dans `sauvegardes\reprise-<date>\`, l'appli reprend depuis cette copie, et l'ancien
//! dossier n'est jamais modifié. Ce qui n'a pas pu être repris est noté et dit (contrat, « Reprise des données »).
//!
//! Un ancien dossier qui garde des modèles ou un moteur ne se double pas : l'appli les laisse sur place
//! ([`une_fois_sans`]), et le bilan les nomme. Il nomme aussi les liens et les jonctions, que la copie ne suit pas. Une
//! appli qui convertit ses données elle-même note ce qu'elle a fait ([`noter`]), sans copie du dossier.
//!
//! **Une seule fois**, quoi qu'il arrive : rejouée, la reprise écraserait des données neuves. Le témoin s'écrit donc avant
//! que l'appli reprenne quoi que ce soit, à l'état « commencée », puis se complète ; et une trace va dans
//! `reglages.json`, pour survivre à un ménage de `sauvegardes\`. Seule l'absence des deux vaut « pas faite ». Une
//! reprise coupée en route n'est pas recommencée : rien ne dit ce qui avait déjà été repris. L'utilisateur l'apprend, et
//! la copie de l'ancien dossier reste. Coupée plus tôt, pendant la copie, elle repart de zéro : la moitié de copie, qui
//! porte encore sa marque, est retirée avant.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::donnees::{
    self, DOSSIER_CACHE, DOSSIER_PROGRAMME, DOSSIER_SAUVEGARDES, FICHIER_JOURNAL, FICHIER_REGLAGES,
};
use crate::{Dossier, installation, journal, reglages};

/// Le témoin de la reprise, dans `sauvegardes\` : sa présence dit qu'elle a eu lieu, ou commencé.
pub const TEMOIN: &str = "reprise.json";

/// Ce que dit le témoin d'une reprise commencée, tant que sa fin n'est pas notée : ce qui est repris, puis ce qui ne
/// l'est pas.
const REPRIS_SANS_LISTE: &str =
    "peut-être une partie des données, ou toutes : la fin de la reprise n'a pas été notée";
const PEUT_MANQUER: &str = "ce qui manque peut-être : la reprise n'est pas recommencée, pour ne rien écraser";

/// Le début du nom d'une copie de l'ancien dossier, dans `sauvegardes\` ; la date suit.
const PREFIXE_COPIE: &str = "reprise-";

/// La marque d'une copie pas encore complète, dans la copie même : un arrêt en route l'y laisse.
const COPIE_EN_COURS: &str = ".aria-copie-en-cours";

/// Combien de liens le bilan nomme ; il compte les autres.
const LIENS_NOMMES: usize = 10;

/// Ce que la reprise a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bilan {
    /// L'ancien dossier.
    pub ancien: String,
    /// La copie de l'ancien dossier, d'où l'appli a repris ; vide s'il n'y avait rien, ou pas de copie ([`noter`]).
    pub copie: String,
    /// Ce qui a été repris, une ligne par élément.
    pub repris: Vec<String>,
    /// Ce qui n'a pas pu l'être, avec la raison ; puis ce que la copie a laissé sur place ([`une_fois_sans`]), liens
    /// compris.
    pub non_repris: Vec<String>,
}

/// Le témoin tel qu'il s'écrit : le bilan, et `commencee` tant que la fin de la reprise n'est pas notée. Sans ce champ
/// (socle 2.19 et d'avant, ou témoin écrit par l'appli), la reprise est faite ; et un socle d'avant, qui ne le connaît
/// pas, ne rejoue pas une reprise commencée.
#[derive(Serialize, Deserialize)]
struct Temoin {
    #[serde(flatten)]
    bilan: Bilan,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    commencee: bool,
}

/// Où en est la reprise.
enum Etat {
    /// Ni témoin, ni trace.
    PasFaite,
    /// Commencée, et rien ne dit qu'elle soit allée au bout : l'appli a été coupée, ou rien ne s'écrivait plus.
    SansFin(Bilan),
    Faite,
}

/// Où en est la reprise, d'après la trace des réglages, puis le témoin. Un témoin abîmé reste celui d'une reprise faite.
///
/// # Errors
/// Rien ne le dit : le témoin est là mais ne s'ouvre pas (tenu, accès refusé), ou il manque et les réglages ne s'ouvrent
/// pas. Ce n'est pas « pas faite » : rien ne se reprend.
fn etat(dossier: &Dossier) -> Result<Etat, String> {
    let trace = reglages::reprise_tracee(dossier);
    if matches!(trace, Ok(true)) {
        return Ok(Etat::Faite);
    }
    let chemin = dossier.sauvegardes().join(TEMOIN);
    match fs::read(&chemin) {
        Ok(texte) => Ok(match serde_json::from_slice(&texte) {
            Ok(Temoin {
                bilan,
                commencee: true,
            }) => Etat::SansFin(bilan),
            _ => Etat::Faite,
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match trace {
            Ok(_) => Ok(Etat::PasFaite),
            Err(e) => Err(format!("{} ne se lit pas : {e}", dossier.reglages().display())),
        },
        Err(e) => Err(format!(
            "le témoin de la reprise ne se lit pas : {} : {e}",
            chemin.display()
        )),
    }
}

/// Le bilan de la reprise déjà faite ; `None` si elle n'a pas eu lieu. Il est vide quand seule la trace des réglages
/// reste : `sauvegardes\` a été vidé, ou le témoin ne se lit plus.
pub fn bilan(dossier: &Dossier) -> Option<Bilan> {
    fs::read(dossier.sauvegardes().join(TEMOIN))
        .ok()
        .and_then(|texte| serde_json::from_slice(&texte).ok())
        .or_else(|| matches!(reglages::reprise_tracee(dossier), Ok(true)).then(Bilan::default))
}

/// `enfant` est-il `parent` lui-même ou rangé dedans ? Chemins comparés comme Windows, sans tenir compte de la casse.
pub(crate) fn est_dans(enfant: &str, parent: &str) -> bool {
    enfant == parent
        || enfant
            .strip_prefix(parent)
            .is_some_and(|reste| reste.starts_with(['\\', '/']))
}

/// `fichier` est-il dans `exclus` ? Son nom d'abord : canoniser chaque fichier ralentirait toute la copie.
fn est_exclu(fichier: &Path, exclus: &[String]) -> bool {
    let nom = fichier
        .file_name()
        .map(|nom| nom.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    exclus.iter().any(|e| e.ends_with(&nom)) && exclus.contains(&installation::chemin_comparable(fichier))
}

/// Copie un dossier et tout ce qu'il contient, sauf les dossiers et fichiers de `exclus` (sous leur forme comparable,
/// voir `installation::chemin_comparable`) et tout dossier qui contient `vers` : sinon la copie se recopierait sans fin.
/// Les liens et les jonctions ne sont ni suivis, ni copiés : elle les rend.
pub(crate) fn copier_dossier(de: &Path, vers: &Path, exclus: &[String]) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(vers)?;
    let destination = installation::chemin_comparable(vers);
    let mut liens = Vec::new();
    for entree in fs::read_dir(de)? {
        let entree = entree?;
        let genre = entree.file_type()?;
        let cible = vers.join(entree.file_name());
        if genre.is_dir() {
            let source = installation::chemin_comparable(&entree.path());
            if exclus.contains(&source) || est_dans(&destination, &source) {
                continue;
            }
            liens.extend(copier_dossier(&entree.path(), &cible, exclus)?);
        } else if genre.is_symlink() {
            liens.push(entree.path());
        } else if genre.is_file() && !est_exclu(&entree.path(), exclus) {
            fs::copy(entree.path(), &cible)?;
        }
    }
    Ok(liens)
}

/// Ce que la copie laisse de côté. Reprise sur place (l'ancien dossier est le dossier de données lui-même, comme
/// quand une appli passe sur le socle en gardant son `.Aria-<Nom>`) : les dossiers que le socle gère, `sauvegardes\`
/// (où va la copie), `cache\` et `programme\`. Ailleurs : rien.
fn exclus(dossier: &Dossier, ancien: &Path) -> Vec<String> {
    if !installation::meme_dossier(ancien, dossier.racine()) {
        return Vec::new();
    }
    // `programme\` du profil compte aussi pour une appli élevée, dont le programme est ailleurs.
    [
        dossier.sauvegardes(),
        dossier.cache(),
        dossier.programme(),
        dossier.racine().join(crate::donnees::DOSSIER_PROGRAMME),
    ]
    .iter()
    .map(|d| installation::chemin_comparable(d))
    .collect()
}

/// Copie l'ancien dossier dans `copie`, sans les éléments de sa racine nommés dans `sans`. Rend ce qui n'est pas dans
/// la copie, une ligne par élément : ceux-là, sous leur nom sur le disque, puis les liens.
fn copier_sans(dossier: &Dossier, ancien: &Path, copie: &Path, sans: &[&str]) -> io::Result<Vec<String>> {
    let sans: Vec<String> = sans.iter().map(|nom| nom.to_lowercase()).collect();
    let mut ecartes = exclus(dossier, ancien);
    let mut laisses = Vec::new();
    for entree in fs::read_dir(ancien)? {
        let entree = entree?;
        let nom = entree.file_name().to_string_lossy().into_owned();
        // Un lien se dit avec les autres : l'écarter ici, sous sa forme canonisée, écarterait sa cible.
        if sans.contains(&nom.to_lowercase()) && !entree.file_type()?.is_symlink() {
            ecartes.push(installation::chemin_comparable(&entree.path()));
            laisses.push(format!("« {nom} » : laissé sur place, hors de la copie"));
        }
    }
    laisses.sort();
    let mut liens = copier_dossier(ancien, copie, &ecartes)?;
    if installation::meme_dossier(ancien, dossier.racine()) {
        // Un dossier que le socle gère peut être un lien lui aussi : rien à en dire. Son nom suffit à le reconnaître,
        // sans ouvrir sa cible : un disque réseau absent ferait attendre le lancement.
        liens.retain(|lien| {
            let nom = lien.strip_prefix(ancien).unwrap_or(lien).as_os_str();
            ![DOSSIER_SAUVEGARDES, DOSSIER_CACHE, DOSSIER_PROGRAMME]
                .iter()
                .any(|gere| nom.eq_ignore_ascii_case(gere))
        });
    }
    laisses.extend(dire_les_liens(ancien, liens));
    Ok(laisses)
}

/// Une ligne par lien laissé de côté, avec l'endroit où il mène s'il se lit. Les plus proches de la racine d'abord, ce
/// sont eux qui cachent le plus (des modèles sur un autre disque) ; au-delà de [`LIENS_NOMMES`], leur nombre.
fn dire_les_liens(ancien: &Path, mut liens: Vec<PathBuf>) -> Vec<String> {
    liens.sort_by_cached_key(|lien| (lien.components().count(), lien.clone()));
    let mut lignes: Vec<String> = liens
        .iter()
        .take(LIENS_NOMMES)
        .map(|lien| {
            let nom = lien.strip_prefix(ancien).unwrap_or(lien).display();
            let vers = ou_mene(lien).map_or_else(String::new, |cible| format!(" vers {}", cible.display()));
            format!("« {nom} » : lien{vers}, laissé sur place, hors de la copie")
        })
        .collect();
    match liens.len().saturating_sub(LIENS_NOMMES) {
        0 => {}
        1 => lignes.push("et 1 autre lien, laissé sur place, hors de la copie".to_owned()),
        autres => lignes.push(format!(
            "et {autres} autres liens, laissés sur place, hors de la copie"
        )),
    }
    lignes
}

/// Où mène un lien ou une jonction, s'il se lit. Un lien relatif part du dossier où il est.
fn ou_mene(lien: &Path) -> Option<PathBuf> {
    let cible = fs::read_link(lien).ok()?;
    std::path::absolute(lien.parent()?.join(cible)).ok()
}

/// Les noms que la reprise laisse sur place ([`une_fois_sans`], `Appli::reprendre_sans`) sont-ils acceptables ? Un nom
/// seul, à la racine de l'ancien dossier, sans `..` ni séparateur, ni point ou espace final ; jamais `reglages.json` ni
/// `journal.json`, que la reprise copie toujours.
///
/// # Errors
/// Le premier nom refusé, avec la raison.
pub fn verifier_laisses(noms: &[&str]) -> Result<(), String> {
    for nom in noms {
        let refus = |raison: &str| Err(format!("laisser sur place à la reprise « {nom} » : {raison}"));
        if nom.trim().is_empty() || *nom == "." || *nom == ".." || nom.contains(['\\', '/', ':']) {
            return refus("un nom seul est attendu, à la racine de l'ancien dossier");
        }
        if nom.ends_with(['.', ' ']) {
            return refus("un nom ne finit ni par un point ni par une espace");
        }
        if [FICHIER_REGLAGES, FICHIER_JOURNAL]
            .iter()
            .any(|r| r.eq_ignore_ascii_case(nom))
        {
            return refus("les réglages et le journal se copient toujours");
        }
    }
    Ok(())
}

/// Reprend une seule fois les données de l'ancien dossier `ancien` : le copie, appelle `reprendre` sur la copie,
/// puis note le bilan au journal et dans le témoin. Rien si la reprise a déjà eu lieu ; un bilan vide si l'ancien
/// dossier n'existe pas.
///
/// Une reprise commencée à un lancement précédent, et dont la fin n'est notée nulle part, n'est pas recommencée :
/// `reprendre` n'est pas appelé, et le bilan rendu dit qu'il peut manquer des données.
///
/// `reprendre` reçoit la copie et le dossier de données, et remplit `repris` et `non_repris`.
///
/// `ancien` peut être le dossier de données lui-même (reprise sur place) : la copie laisse alors de côté
/// `sauvegardes\`, `cache\` et `programme\`, que le socle gère. Elle ne recopie jamais le dossier où elle s'écrit.
///
/// # Errors
/// La copie de l'ancien dossier ou l'écriture du témoin échouent, ou rien ne dit si la reprise a déjà eu lieu (le témoin
/// ou les réglages ne s'ouvrent pas) : `reprendre` n'est pas appelé, aucune copie partielle ne reste, et la reprise sera
/// retentée au prochain lancement. Après `reprendre`, plus rien n'est une erreur : un bilan qui ne s'écrit pas se dit au
/// journal.
pub fn une_fois(
    dossier: &Dossier,
    ancien: &Path,
    reprendre: impl FnOnce(&Path, &Dossier, &mut Bilan),
) -> Result<Option<Bilan>, String> {
    une_fois_sans(dossier, ancien, &[], reprendre)
}

/// [`une_fois`], en laissant sur place les éléments de la racine de l'ancien dossier nommés dans `sans` : des modèles,
/// un moteur, que la copie doublerait et dont un seul fichier verrouillé reporterait toute la reprise. La copie n'y
/// entre pas, et chacun est dit à l'utilisateur par son nom, dans `non_repris` et au journal.
///
/// Des noms seuls (voir [`verifier_laisses`]), comparés sans tenir compte de la casse, comme Windows ; un nom qui n'est
/// pas dans l'ancien dossier ne compte pas.
///
/// # Errors
/// Celles de [`une_fois`], ou un nom refusé : rien n'est repris.
pub fn une_fois_sans(
    dossier: &Dossier,
    ancien: &Path,
    sans: &[&str],
    reprendre: impl FnOnce(&Path, &Dossier, &mut Bilan),
) -> Result<Option<Bilan>, String> {
    verifier_laisses(sans)?;
    let mut bilan = Bilan {
        ancien: ancien.display().to_string(),
        ..Bilan::default()
    };
    match etat(dossier)? {
        Etat::PasFaite => {}
        Etat::Faite => {
            remettre(dossier, bilan.ancien);
            return Ok(None);
        }
        Etat::SansFin(bilan) => {
            let resume = format!(
                "commencée à un lancement précédent, sans fin notée ; l'ancien dossier est copié dans {}",
                bilan.copie
            );
            conclure(dossier, &bilan, &resume);
            return Ok(Some(bilan));
        }
    }
    if ancien.is_dir() {
        let coupees = retirer_les_copies_coupees(dossier);
        let horodatage = crate::maintenant().unix_timestamp();
        let copie: PathBuf = dossier.sauvegardes().join(format!("{PREFIXE_COPIE}{horodatage}"));
        bilan.copie = copie.display().to_string();
        // Un dossier neuf : le retirer, ici ou au prochain lancement, n'emporte rien d'autre que cette copie.
        fs::create_dir_all(dossier.sauvegardes())
            .and_then(|()| fs::create_dir(&copie))
            .map_err(|e| format!("l'ancien dossier n'a pas pu être copié : {e}"))?;
        let laisses = commencer(dossier, ancien, &copie, sans, &bilan).inspect_err(|_| {
            // Pas de copie sans reprise : celle-ci est retentée au prochain lancement, et en laisserait une de plus à
            // chaque fois.
            let _ = retirer_copie(&copie);
        })?;
        reprendre(&copie, dossier, &mut bilan);
        // Après l'appli, qui peut avoir posé sa propre liste : ce qui n'est pas dans la copie se dit toujours.
        bilan.non_repris.extend(laisses);
        // Le journal aussi attend : sur place, celui de l'ancienne version n'est réécrit qu'une fois copié et repris.
        for ligne in coupees {
            journal::consigner(dossier, "reprise", &ligne);
        }
    } else if let Some(coupee) = copies_coupees(dossier).pop() {
        // L'ancien dossier a disparu depuis : cette moitié est peut-être tout ce qui en reste. Elle est gardée et dite.
        bilan.copie = coupee.display().to_string();
        bilan.non_repris.push(
            "l'ancien dossier : il n'est plus là, et sa copie, coupée en route, est incomplète".to_owned(),
        );
    }
    let resume = if bilan.copie.is_empty() {
        format!("rien à reprendre ({} n'existe pas)", bilan.ancien)
    } else {
        format!(
            "{} élément(s) repris, {} non repris, depuis une copie de {}",
            bilan.repris.len(),
            bilan.non_repris.len(),
            bilan.ancien
        )
    };
    conclure(dossier, &bilan, &resume);
    Ok(Some(bilan))
}

/// Note une reprise que l'appli a faite elle-même, à la place de [`une_fois`] et d'`Appli::reprendre` (elle convertit ses
/// données sur place) : le témoin et le journal, sans rien copier. « Ranger l'ancienne version » peut alors se proposer.
///
/// À appeler à chaque lancement, une fois la conversion réussie : seule la première fois compte. Rend le bilan noté, ou
/// `None` si une reprise l'était déjà ; rien n'est alors réécrit ni consigné.
///
/// `bilan.ancien` vide veut dire le dossier de données lui-même. `bilan.copie` est le dossier où l'appli a gardé les
/// originaux ; vide, l'assistant du premier lancement ne parle pas de la reprise. L'appli tient elle-même le contrat :
/// copier avant de convertir, et dire ce qu'elle n'a pas pu reprendre.
///
/// # Errors
/// Le témoin ne s'écrit pas, ou rien ne dit s'il l'est déjà : rien n'est consigné, et l'appli rappelle `noter` au
/// prochain lancement.
pub fn noter(dossier: &Dossier, mut bilan: Bilan) -> Result<Option<Bilan>, String> {
    if bilan.ancien.is_empty() {
        bilan.ancien = dossier.racine().display().to_string();
    }
    if matches!(etat(dossier)?, Etat::Faite) {
        remettre(dossier, bilan.ancien);
        return Ok(None);
    }
    let resume = if bilan.repris.is_empty() && bilan.non_repris.is_empty() {
        format!("rien à reprendre dans {}", bilan.ancien)
    } else {
        format!(
            "{} élément(s) repris, {} non repris, depuis {}",
            bilan.repris.len(),
            bilan.non_repris.len(),
            bilan.ancien
        )
    };
    ecrire_temoin(dossier, bilan.clone(), false)?;
    consigner(dossier, &bilan, &resume);
    Ok(Some(bilan))
}

/// La reprise au lancement de l'appli ([`une_fois_sans`]) : rend ce que l'utilisateur doit savoir avant sa fenêtre, ou
/// rien quand tout s'est passé comme prévu.
#[cfg(any(feature = "fenetre", test))]
pub(crate) fn au_lancement(
    dossier: &Dossier,
    ancien: &Path,
    sans: &[&str],
    reprendre: impl FnOnce(&Path, &Dossier, &mut Bilan),
) -> Option<String> {
    let nom = crate::identite::nom();
    let sans_fin = matches!(etat(dossier), Ok(Etat::SansFin(_)));
    let raison = match une_fois_sans(dossier, ancien, sans, reprendre) {
        Ok(bilan) => {
            return bilan.filter(|_| sans_fin).map(|bilan| {
                format!(
                    "{nom} a commencé à reprendre les données de l'ancienne version, mais la fin n'a pas été notée : il \
                     peut en manquer.\n\n\
                     Vérifie ce qui est là. La reprise n'est pas recommencée, pour ne rien écraser ; ce qui manque est \
                     dans la copie de l'ancien dossier, faite juste avant :\n{}",
                    bilan.copie
                )
            });
        }
        Err(raison) => raison,
    };
    let dire = |suite: &str| journal::consigner(dossier, "reprise", &format!("{suite} : {raison}"));
    // Un témoin est là, mais ne s'ouvre pas : une reprise a déjà eu lieu, et rien ne dit que ses données manquent.
    if !matches!(dossier.sauvegardes().join(TEMOIN).try_exists(), Ok(false)) {
        dire("rien n'est repris à ce lancement");
        return None;
    }
    dire("reportée au prochain lancement");
    Some(format!(
        "{nom} n'a pas pu reprendre les données de l'ancienne version : {raison}\n\n\
         L'appli s'ouvre sans elles. Ferme ce qui utilise l'ancien dossier, ou libère de la place sur le disque, puis \
         relance l'appli : la reprise sera retentée."
    ))
}

/// [`au_lancement`] d'une appli qui s'ouvre avec la session, où aucune boîte ne se montre. Une reprise restée sans fin ne se
/// dit qu'une fois : elle attend un lancement où l'utilisateur la voit.
#[cfg(any(feature = "fenetre", test))]
pub(crate) fn au_lancement_silencieux(
    dossier: &Dossier,
    ancien: &Path,
    sans: &[&str],
    reprendre: impl FnOnce(&Path, &Dossier, &mut Bilan),
) {
    if matches!(etat(dossier), Ok(Etat::SansFin(_))) {
        let attente = "la fin de la dernière n'est notée nulle part : l'appli le dira quand elle s'ouvrira avec sa fenêtre";
        journal::consigner(dossier, "reprise", attente);
    } else {
        let _ = au_lancement(dossier, ancien, sans, reprendre);
    }
}

/// Remplit une copie neuve par `remplir`. Tant qu'elle n'est pas complète, elle porte la marque [`COPIE_EN_COURS`], que
/// ce processus tient : un arrêt en route la laisse, libre, et le lancement suivant sait que la copie est incomplète.
fn marquer_en_cours<T>(copie: &Path, remplir: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    let marque = copie.join(COPIE_EN_COURS);
    let mut neuve = fs::File::options();
    neuve.write(true).create_new(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut neuve, 0);
    let tenue = neuve.open(&marque)?;
    let rempli = remplir()?;
    drop(tenue);
    // Un antivirus peut la garder : elle ne gêne pas, le témoin qui s'écrit ensuite dit que cette copie a servi.
    let _ = fs::remove_file(&marque);
    Ok(rempli)
}

/// Les copies qu'un arrêt a laissées à moitié faites : elles portent leur marque, et plus aucun processus ne la tient.
/// Un dossier sans marque n'en est jamais une : ce peut être la copie entière d'un socle d'avant, dont le témoin a été
/// effacé, ou un dossier de l'appli.
fn copies_coupees(dossier: &Dossier) -> Vec<PathBuf> {
    let Ok(entrees) = fs::read_dir(dossier.sauvegardes()) else {
        return Vec::new();
    };
    entrees
        .flatten()
        .filter(|entree| {
            entree.file_name().to_string_lossy().starts_with(PREFIXE_COPIE)
                && entree.file_type().is_ok_and(|genre| genre.is_dir())
        })
        .map(|entree| entree.path())
        .filter(|copie| fs::File::open(copie.join(COPIE_EN_COURS)).is_ok())
        .collect()
}

/// Retire les copies coupées, et rend ce que le journal doit en dire. Seulement avant de refaire la copie : l'ancien
/// dossier est là, et aucun témoin n'en cite une.
fn retirer_les_copies_coupees(dossier: &Dossier) -> Vec<String> {
    copies_coupees(dossier)
        .iter()
        .map(|copie| match retirer_copie(copie) {
            Ok(()) => format!(
                "une copie coupée en route à un lancement précédent est retirée : {}",
                copie.display()
            ),
            Err(e) => format!(
                "une copie coupée en route n'a pas pu être retirée, tu peux la supprimer : {} : {e}",
                copie.display()
            ),
        })
        .collect()
}

/// Retire une copie, et sa marque en dernier : si elle ne part pas en entier, elle reste reconnaissable.
fn retirer_copie(copie: &Path) -> io::Result<()> {
    let marque = copie.join(COPIE_EN_COURS);
    for entree in fs::read_dir(copie)? {
        let entree = entree?;
        if entree.path() == marque {
            continue;
        }
        if entree.file_type()?.is_dir() {
            fs::remove_dir_all(entree.path())?;
        } else {
            fs::remove_file(entree.path())?;
        }
    }
    fs::remove_dir_all(copie)
}

/// Copie l'ancien dossier dans `copie`, puis écrit le témoin d'une reprise commencée : avant que l'appli reprenne quoi que
/// ce soit, sinon un arrêt en route ferait rejouer la reprise. Rend ce que la copie laisse de côté, une ligne par élément.
fn commencer(
    dossier: &Dossier,
    ancien: &Path,
    copie: &Path,
    sans: &[&str],
    bilan: &Bilan,
) -> Result<Vec<String>, String> {
    let laisses = marquer_en_cours(copie, || copier_sans(dossier, ancien, copie, sans))
        .map_err(|e| format!("l'ancien dossier n'a pas pu être copié : {e}"))?;
    let mut commencee = bilan.clone();
    commencee.repris.push(REPRIS_SANS_LISTE.to_owned());
    commencee.non_repris.push(PEUT_MANQUER.to_owned());
    commencee.non_repris.extend_from_slice(&laisses);
    ecrire_temoin(dossier, commencee, true)?;
    Ok(laisses)
}

fn ecrire_temoin(dossier: &Dossier, bilan: Bilan, commencee: bool) -> Result<(), String> {
    let texte = serde_json::to_string_pretty(&Temoin { bilan, commencee }).map_err(|e| e.to_string())?;
    donnees::ecrire_entier(&dossier.sauvegardes().join(TEMOIN), texte.as_bytes())
        .map_err(|e| format!("le témoin de la reprise n'a pas pu être écrit : {e}"))
}

/// Pose la trace de la reprise dans les réglages. Si elle ne s'écrit pas, le témoin suffit, et le prochain lancement la
/// pose de nouveau.
fn tracer(dossier: &Dossier) {
    if let Err(e) = reglages::tracer_reprise(dossier) {
        journal::consigner(
            dossier,
            "reprise",
            &format!("faite, mais les réglages n'ont pas pu en garder la trace : {e}"),
        );
    }
}

/// Une reprise déjà faite : le témoin et la trace se remettent l'un par l'autre. Un socle d'avant ne laissait pas de
/// trace, et vider `sauvegardes\` emporte le témoin. Ce qui avait été repris n'est alors plus connu : le témoin remis ne
/// nomme que l'ancien dossier.
fn remettre(dossier: &Dossier, ancien: String) {
    tracer(dossier);
    if matches!(dossier.sauvegardes().join(TEMOIN).try_exists(), Ok(false)) {
        let bilan = Bilan {
            ancien,
            ..Bilan::default()
        };
        // S'il ne s'écrit pas, la trace suffit.
        let _ = ecrire_temoin(dossier, bilan, false);
    }
}

/// Note la fin d'une reprise, ou d'une reprise coupée. L'appli a déjà repris : un témoin qui ne s'écrit pas se dit au
/// journal, et celui de l'état « commencée » empêche de la rejouer.
fn conclure(dossier: &Dossier, bilan: &Bilan, resume: &str) {
    if let Err(e) = ecrire_temoin(dossier, bilan.clone(), false) {
        journal::consigner(dossier, "reprise", &e);
    }
    consigner(dossier, bilan, resume);
}

/// La trace dans les réglages, puis le journal : `resume`, et une ligne par élément non repris.
fn consigner(dossier: &Dossier, bilan: &Bilan, resume: &str) {
    tracer(dossier);
    journal::consigner(dossier, "reprise", resume);
    for ligne in &bilan.non_repris {
        journal::consigner(dossier, "reprise", &format!("non repris : {ligne}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une copie qui échoue en route ne laisse pas sa moitié dans `sauvegardes\`, et la reprise est retentée au
    /// prochain lancement : sinon chaque lancement en ajoute une, et le disque se remplit sans un mot.
    #[cfg(windows)]
    #[test]
    fn une_copie_qui_echoue_ne_laisse_pas_sa_moitie() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let ancien = temp.path().join("ancien");
        fs::create_dir_all(&ancien).unwrap();
        fs::write(ancien.join("a.txt"), "a").unwrap();
        fs::write(ancien.join("b.txt"), "b").unwrap();
        // Un fichier tenu ouvert sans partage : la copie ne peut pas le lire.
        let _tenu = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(ancien.join("b.txt"))
            .unwrap();
        let erreur = une_fois(&dossier, &ancien, |_, _, _| {
            panic!("la reprise ne part pas d'une copie incomplète")
        })
        .unwrap_err();
        assert!(erreur.contains("copié"), "{erreur}");
        let restes: Vec<String> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(restes.iter().all(|n| !n.starts_with("reprise-")), "{restes:?}");
        assert!(bilan(&dossier).is_none(), "la reprise sera retentée");
    }

    #[test]
    fn la_reprise_part_d_une_copie_et_ne_se_fait_qu_une_fois() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let ancien = temp.path().join("ancien");
        fs::create_dir_all(ancien.join("sous")).unwrap();
        fs::write(ancien.join("config.ini"), "a=1").unwrap();
        fs::write(ancien.join("sous").join("illisible.bin"), "?").unwrap();
        let bilan = une_fois(&dossier, &ancien, |copie, _, bilan| {
            assert!(copie.join("config.ini").is_file());
            // La copie peut être modifiée : l'ancien dossier, jamais.
            fs::write(copie.join("config.ini"), "touche").unwrap();
            bilan.repris.push("config.ini".to_owned());
            bilan
                .non_repris
                .push("sous/illisible.bin : format inconnu".to_owned());
        })
        .unwrap()
        .unwrap();
        assert_eq!(fs::read_to_string(ancien.join("config.ini")).unwrap(), "a=1");
        assert_eq!(bilan.repris, ["config.ini"]);
        assert_eq!(super::bilan(&dossier), Some(bilan));
        let encore = une_fois(&dossier, &ancien, |_, _, _| panic!("déjà faite")).unwrap();
        assert_eq!(encore, None);
    }

    #[test]
    fn la_reprise_sur_place_ne_recopie_pas_les_dossiers_du_socle() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let racine = dossier.racine().to_path_buf();
        fs::write(racine.join("config.json"), "{}").unwrap();
        fs::create_dir_all(racine.join("data")).unwrap();
        fs::write(racine.join("data").join("db.sqlite3"), "coffre").unwrap();
        fs::write(dossier.sauvegardes().join("ancienne.zip"), "z").unwrap();
        fs::write(dossier.cache().join("vue.bin"), "c").unwrap();
        fs::create_dir_all(dossier.programme()).unwrap();
        fs::write(dossier.programme().join("Aria-Essai.exe"), "exe").unwrap();
        let bilan = une_fois(&dossier, &racine, |copie, _, bilan| {
            assert!(copie.join("config.json").is_file());
            assert!(copie.join("data").join("db.sqlite3").is_file());
            for socle in ["sauvegardes", "cache", "programme"] {
                assert!(!copie.join(socle).exists(), "{socle} ne doit pas être copié");
            }
            bilan.repris.push("config.json".to_owned());
        })
        .unwrap()
        .unwrap();
        assert_eq!(bilan.repris, ["config.json"]);
        // La copie est la seule entrée nouvelle de sauvegardes\, à côté de ce qui y était et du témoin.
        let mut entrees: Vec<String> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        entrees.sort();
        assert_eq!(entrees.len(), 3, "{entrees:?}");
        assert!(entrees.iter().any(|e| e.starts_with("reprise-")));
    }

    /// Un dossier de données neuf, et un ancien dossier qui garde un réglage, des modèles et un moteur.
    fn ancien_avec_modeles() -> (tempfile::TempDir, Dossier, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let ancien = temp.path().join("ancien");
        fs::create_dir_all(ancien.join("Modeles").join("texte")).unwrap();
        fs::create_dir_all(ancien.join("moteurs")).unwrap();
        fs::write(ancien.join("config.ini"), "a=1").unwrap();
        fs::write(ancien.join("Modeles").join("texte").join("gros.gguf"), "lourd").unwrap();
        fs::write(ancien.join("moteurs").join("serveur.exe"), "moteur").unwrap();
        (temp, dossier, ancien)
    }

    #[test]
    fn un_dossier_laisse_de_cote_n_est_pas_copie() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        une_fois_sans(&dossier, &ancien, &["modeles", "moteurs"], |copie, _, _| {
            assert!(copie.join("config.ini").is_file());
            assert!(!copie.join("Modeles").exists(), "les modèles ne se copient pas");
            assert!(!copie.join("moteurs").exists(), "le moteur ne se copie pas");
        })
        .unwrap()
        .unwrap();
        // L'ancien dossier n'a pas bougé.
        let gros = ancien.join("Modeles").join("texte").join("gros.gguf");
        assert_eq!(fs::read_to_string(gros).unwrap(), "lourd");
        assert!(ancien.join("moteurs").join("serveur.exe").is_file());
    }

    /// L'utilisateur ne doit pas croire que tout est copié : chaque élément laissé est dit, sous son nom sur le disque.
    /// Un nom déclaré qui n'y est pas ne se dit pas.
    #[test]
    fn ce_qui_est_laisse_sur_place_est_dit_au_bilan_et_au_journal() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let bilan = une_fois_sans(
            &dossier,
            &ancien,
            &["moteurs", "MODELES", "absent"],
            |_, _, bilan| {
                bilan.repris.push("config.ini".to_owned());
                // Une appli peut poser sa liste au lieu d'y ajouter.
                bilan.non_repris = vec!["thème : inconnu ici".to_owned()];
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            bilan.non_repris,
            [
                "thème : inconnu ici",
                "« Modeles » : laissé sur place, hors de la copie",
                "« moteurs » : laissé sur place, hors de la copie",
            ]
        );
        assert_eq!(super::bilan(&dossier), Some(bilan), "le témoin le dit aussi");
        let lignes: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
        for nom in ["Modeles", "moteurs"] {
            let attendue = format!("non repris : « {nom} » : laissé sur place, hors de la copie");
            assert!(lignes.contains(&attendue), "{lignes:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn un_fichier_verrouille_dans_un_dossier_laisse_ne_reporte_pas_la_reprise() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_t, dossier, ancien) = ancien_avec_modeles();
        // Un moteur qui tourne encore : tenu ouvert sans partage, la copie ne pourrait pas le lire.
        let _tenu = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(ancien.join("moteurs").join("serveur.exe"))
            .unwrap();
        let bilan = une_fois_sans(&dossier, &ancien, &["moteurs"], |copie, _, _| {
            assert!(copie.join("config.ini").is_file());
        });
        assert!(bilan.is_ok(), "{bilan:?}");
    }

    #[test]
    fn un_dossier_du_meme_nom_plus_bas_est_copie() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        fs::create_dir_all(ancien.join("data").join("modeles")).unwrap();
        fs::write(ancien.join("data").join("modeles").join("liste.json"), "[]").unwrap();
        let bilan = une_fois_sans(&dossier, &ancien, &["modeles"], |copie, _, _| {
            assert!(copie.join("data").join("modeles").join("liste.json").is_file());
            assert!(!copie.join("Modeles").exists());
        })
        .unwrap()
        .unwrap();
        assert_eq!(bilan.non_repris.len(), 1, "{bilan:?}");
    }

    #[test]
    fn un_fichier_se_laisse_sur_place_comme_un_dossier() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        fs::write(ancien.join("Modèle.gguf"), "lourd").unwrap();
        let bilan = une_fois_sans(&dossier, &ancien, &["MODÈLE.gguf"], |copie, _, _| {
            assert!(!copie.join("Modèle.gguf").exists());
            assert!(copie.join("config.ini").is_file());
        })
        .unwrap()
        .unwrap();
        assert_eq!(
            bilan.non_repris,
            ["« Modèle.gguf » : laissé sur place, hors de la copie"]
        );
    }

    /// Une jonction, comme celle d'un utilisateur qui a mis ses modèles sur un autre disque.
    #[cfg(windows)]
    fn jonction(lien: &Path, cible: &Path) {
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(lien)
            .arg(cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
    }

    /// La copie ne suit pas les liens. Un lien laissé de côté ne doit pas emporter sa cible, qu'un autre chemin de
    /// l'ancien dossier copie ; et il se dit une seule fois.
    #[cfg(windows)]
    #[test]
    fn laisser_un_lien_n_ecarte_pas_sa_cible() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let lien = ancien.join("raccourci");
        jonction(&lien, &ancien.join("moteurs"));
        let bilan = une_fois_sans(&dossier, &ancien, &["raccourci"], |copie, _, _| {
            assert!(copie.join("moteurs").join("serveur.exe").is_file());
            assert!(!copie.join("raccourci").exists());
        })
        .unwrap()
        .unwrap();
        assert_eq!(
            bilan.non_repris,
            [format!(
                "« raccourci » : lien vers {}, laissé sur place, hors de la copie",
                ancien.join("moteurs").display()
            )]
        );
        // Retire la jonction seule, jamais sa cible.
        fs::remove_dir(&lien).unwrap();
    }

    /// Sans un mot, l'utilisateur croirait ses modèles copiés.
    #[cfg(windows)]
    #[test]
    fn un_lien_est_dit_avec_l_endroit_ou_il_mene() {
        let (temp, dossier, ancien) = ancien_avec_modeles();
        let autre_disque = temp.path().join("autre disque");
        fs::create_dir(&autre_disque).unwrap();
        fs::write(autre_disque.join("gros.gguf"), "lourd").unwrap();
        fs::create_dir(ancien.join("data")).unwrap();
        jonction(&ancien.join("data").join("gguf"), &autre_disque);
        let bilan = une_fois(&dossier, &ancien, |copie, _, _| {
            assert!(copie.join("data").is_dir());
            assert!(
                !copie.join("data").join("gguf").exists(),
                "un lien ne se suit pas"
            );
        })
        .unwrap()
        .unwrap();
        let ligne = format!(
            r"« data\gguf » : lien vers {}, laissé sur place, hors de la copie",
            autre_disque.display()
        );
        assert_eq!(bilan.non_repris, std::slice::from_ref(&ligne));
        assert_eq!(super::bilan(&dossier), Some(bilan), "le témoin le dit aussi");
        let lignes = lignes_du_journal(&dossier);
        assert!(lignes.contains(&format!("non repris : {ligne}")), "{lignes:?}");
    }

    /// Un tas de liens (des paquets) ne noie ni le bilan, ni le lien qui compte : les plus proches de la racine
    /// d'abord, et la liste s'arrête.
    #[cfg(windows)]
    #[test]
    fn au_dela_de_dix_liens_le_bilan_dit_combien_il_en_reste() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let paquets = ancien.join("data").join("paquets");
        fs::create_dir_all(&paquets).unwrap();
        for numero in 1..=11 {
            jonction(&paquets.join(format!("p{numero:02}")), &ancien.join("moteurs"));
        }
        jonction(&ancien.join("zz-gguf"), &ancien.join("Modeles"));
        let bilan = une_fois(&dossier, &ancien, |_, _, _| {}).unwrap().unwrap();
        assert_eq!(bilan.non_repris.len(), 11, "{bilan:?}");
        assert!(
            bilan.non_repris[0].starts_with("« zz-gguf » : lien vers "),
            "{bilan:?}"
        );
        assert!(
            bilan.non_repris[9].starts_with(r"« data\paquets\p09 » : lien vers "),
            "{bilan:?}"
        );
        assert_eq!(
            bilan.non_repris[10],
            "et 2 autres liens, laissés sur place, hors de la copie"
        );
    }

    /// Un lien d'un genre que Windows ne sait pas relire, ou disparu entre-temps.
    #[test]
    fn un_lien_qui_ne_se_lit_pas_est_nomme_quand_meme() {
        let ancien = Path::new("ancien");
        assert_eq!(
            dire_les_liens(ancien, vec![ancien.join("gguf")]),
            ["« gguf » : lien, laissé sur place, hors de la copie"]
        );
    }

    /// Sur place, un dossier que le socle gère peut être un lien (un cache sur un autre disque) : il ne se reprend pas,
    /// il n'y a rien à en dire.
    #[cfg(windows)]
    #[test]
    fn sur_place_un_lien_que_le_socle_gere_ne_se_dit_pas() {
        let (temp, dossier) = dossier_neuf();
        let autre_disque = temp.path().join("autre disque");
        fs::create_dir(&autre_disque).unwrap();
        fs::remove_dir(dossier.cache()).unwrap();
        jonction(&dossier.cache(), &autre_disque);
        let racine = dossier.racine().to_path_buf();
        let bilan = une_fois(&dossier, &racine, |_, _, _| {}).unwrap().unwrap();
        assert!(bilan.non_repris.is_empty(), "{bilan:?}");
    }

    /// Sur place, l'appli peut créer pendant la reprise un dossier qu'elle a déclaré : il n'était pas dans l'ancienne
    /// version, rien n'a été laissé.
    #[test]
    fn un_dossier_cree_par_la_reprise_n_est_pas_dit_laisse() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let racine = dossier.racine().to_path_buf();
        let bilan = une_fois_sans(&dossier, &racine, &["modeles"], |_, dossier, _| {
            fs::create_dir_all(dossier.racine().join("modeles")).unwrap();
        })
        .unwrap()
        .unwrap();
        assert!(bilan.non_repris.is_empty(), "{bilan:?}");
    }

    #[test]
    fn seuls_des_noms_a_la_racine_se_laissent_de_cote() {
        assert!(verifier_laisses(&["modeles", "moteurs", "Modèles 3D", "gros.gguf"]).is_ok());
        assert!(verifier_laisses(&[]).is_ok());
        for nom in [
            "",
            " ",
            ".",
            "..",
            r"data\modeles",
            "data/modeles",
            r"C:\modeles",
            "modeles.",
            "modeles ",
            "reglages.json",
            "Journal.JSON",
        ] {
            assert!(
                verifier_laisses(&["moteurs", nom]).is_err(),
                "{nom:?} aurait dû être refusé"
            );
        }
    }

    #[test]
    fn un_nom_refuse_ne_reprend_rien() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let refus = une_fois_sans(&dossier, &ancien, &["reglages.json"], |_, _, _| {
            panic!("la reprise ne part pas avec un nom refusé")
        })
        .unwrap_err();
        assert!(refus.contains("« reglages.json »"), "{refus}");
        assert!(bilan(&dossier).is_none());
        assert_eq!(fs::read_dir(dossier.sauvegardes()).unwrap().count(), 0);
    }

    /// Le témoin d'une appli déjà reprise, tel que l'écrit le socle 2.19.0 : il se relit, et la reprise ne se rejoue pas.
    #[test]
    fn un_temoin_deja_ecrit_se_relit_et_ne_rejoue_pas_la_reprise() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let ecrit = r#"{
  "ancien": "C:\\Ancien",
  "copie": "C:\\Donnees\\sauvegardes\\reprise-1766400000",
  "repris": [
    "config.ini"
  ],
  "nonRepris": [
    "thème : inconnu ici"
  ]
}"#;
        fs::write(dossier.sauvegardes().join(TEMOIN), ecrit).unwrap();
        let relu = bilan(&dossier).unwrap();
        assert_eq!(relu.repris, ["config.ini"]);
        assert_eq!(relu.non_repris, ["thème : inconnu ici"]);
        let encore = une_fois_sans(&dossier, &ancien, &["modeles"], |_, _, _| panic!("déjà faite"));
        assert_eq!(encore, Ok(None));
    }

    /// Ce qu'une appli a converti elle-même, dans son propre dossier de données.
    fn converti() -> Bilan {
        Bilan {
            repris: vec!["journal.json converti, original gardé".to_owned()],
            non_repris: vec!["thème : inconnu ici".to_owned()],
            ..Bilan::default()
        }
    }

    /// Un dossier de données prêt, sans reprise encore.
    fn dossier_neuf() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        (temp, dossier)
    }

    fn lignes_du_journal(dossier: &Dossier) -> Vec<String> {
        journal::lire(dossier)
            .into_iter()
            .filter(|o| o.genre == "reprise")
            .map(|o| o.bilan)
            .collect()
    }

    #[test]
    fn une_reprise_notee_par_l_appli_ecrit_le_temoin_et_le_journal_sans_rien_copier() {
        let (_t, dossier) = dossier_neuf();
        fs::write(dossier.racine().join("modele.gguf"), "lourd").unwrap();
        let note = noter(&dossier, converti()).unwrap().unwrap();
        let racine = dossier.racine().display().to_string();
        assert_eq!(
            note.ancien, racine,
            "sans autre précision, une conversion sur place"
        );
        assert_eq!(bilan(&dossier), Some(note));
        assert_eq!(
            lignes_du_journal(&dossier),
            [
                format!("1 élément(s) repris, 1 non repris, depuis {racine}"),
                "non repris : thème : inconnu ici".to_owned(),
            ]
        );
        let ecrits: Vec<_> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(ecrits, [TEMOIN], "le témoin, et aucune copie");
    }

    #[test]
    fn une_reprise_deja_notee_n_est_ni_reecrite_ni_consignee() {
        let (_t, dossier) = dossier_neuf();
        let premier = noter(&dossier, converti()).unwrap();
        assert!(premier.is_some());
        let lignes = lignes_du_journal(&dossier);
        let encore = noter(&dossier, Bilan::default());
        assert_eq!(encore, Ok(None), "l'appli sait que rien n'a été noté");
        assert_eq!(bilan(&dossier), premier);
        assert_eq!(lignes_du_journal(&dossier), lignes);
    }

    #[test]
    fn un_temoin_qui_ne_s_ecrit_pas_est_une_erreur_et_se_retente() {
        let (_t, dossier) = dossier_neuf();
        // Un dossier à la place du témoin : l'écriture ne peut pas le remplacer.
        let temoin = dossier.sauvegardes().join(TEMOIN);
        fs::create_dir(&temoin).unwrap();
        let erreur = noter(&dossier, converti()).unwrap_err();
        assert!(erreur.contains("témoin") && erreur.contains(TEMOIN), "{erreur}");
        assert!(
            lignes_du_journal(&dossier).is_empty(),
            "rien n'est dit fait qui ne l'est pas"
        );
        // Au lancement suivant, la place est libre.
        fs::remove_dir(&temoin).unwrap();
        assert!(noter(&dossier, converti()).unwrap().is_some());
        assert!(bilan(&dossier).is_some());
    }

    #[test]
    fn une_conversion_qui_n_avait_rien_a_faire_se_note_aussi() {
        let (_t, dossier) = dossier_neuf();
        noter(&dossier, Bilan::default()).unwrap().unwrap();
        assert!(bilan(&dossier).is_some());
        let racine = dossier.racine().display().to_string();
        assert_eq!(
            lignes_du_journal(&dossier),
            [format!("rien à reprendre dans {racine}")]
        );
    }

    /// Ce qu'attend une appli qui convertit ses données elle-même : « Ranger l'ancienne version » se propose et marche.
    #[test]
    fn une_reprise_notee_ouvre_le_rangement_de_l_ancienne_version() {
        use crate::ancienne_version::{Restes, apercu, ranger};
        let (_t, dossier) = dossier_neuf();
        fs::write(dossier.racine().join("aria.yaml"), "a: 1").unwrap();
        // Aucune entrée de démarrage déclarée : le registre n'est ni lu ni changé.
        let restes = Restes {
            dans_le_dossier: vec!["aria.yaml".to_owned()],
            ..Restes::default()
        };
        assert!(!apercu(&dossier, &restes).reprise_faite);
        noter(&dossier, converti()).unwrap();
        assert!(apercu(&dossier, &restes).reprise_faite);
        let range = ranger(&dossier, &restes).unwrap();
        assert_eq!(range.ranges.len(), 1, "{range:?}");
        assert!(!dossier.racine().join("aria.yaml").exists());
    }

    /// Un dossier de données prêt, et un ancien dossier qui garde une note.
    fn ancien_avec_une_note() -> (tempfile::TempDir, Dossier, PathBuf) {
        let (temp, dossier) = dossier_neuf();
        let ancien = temp.path().join("ancien");
        fs::create_dir(&ancien).unwrap();
        fs::write(ancien.join("note.txt"), "ancienne").unwrap();
        (temp, dossier, ancien)
    }

    /// Reprend la note, comme le ferait une appli : celle du dossier de données est remplacée.
    fn reprendre_la_note(copie: &Path, dossier: &Dossier, bilan: &mut Bilan) {
        fs::copy(copie.join("note.txt"), dossier.racine().join("note.txt")).unwrap();
        bilan.repris.push("la note".to_owned());
    }

    /// Une reprise qui ne doit plus avoir lieu.
    fn jamais(_: &Path, _: &Dossier, _: &mut Bilan) {
        panic!("la reprise se rejoue");
    }

    /// L'utilisateur fait de la place : `sauvegardes\` part en entier, et l'appli la recrée au lancement.
    fn vider_les_sauvegardes(dossier: &Dossier) {
        fs::remove_dir_all(dossier.sauvegardes()).unwrap();
        dossier.preparer().unwrap();
    }

    fn temoin(dossier: &Dossier) -> PathBuf {
        dossier.sauvegardes().join(TEMOIN)
    }

    /// L'ancien dossier est encore là : ses données ne repassent pas sur les neuves.
    #[test]
    fn vider_les_sauvegardes_ne_rejoue_pas_la_reprise() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        vider_les_sauvegardes(&dossier);
        assert!(bilan(&dossier).is_some(), "une reprise faite le reste");
        assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None));
    }

    /// Le témoin et la trace se remettent l'un par l'autre à chaque lancement : perdre l'un, puis l'autre, ne rejoue rien.
    #[test]
    fn des_reglages_abimes_apres_un_menage_ne_rejouent_pas_la_reprise() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        vider_les_sauvegardes(&dossier);
        assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None));
        fs::write(dossier.reglages(), "{ \"fond\": une virgule oubliée").unwrap();
        assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None));
    }

    /// Le témoin seul, sans trace ailleurs : ce que laisse le socle 2.19.0, ou une appli qui l'écrit elle-même.
    #[test]
    fn la_reprise_d_un_socle_d_avant_survit_aussi_au_menage() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        fs::write(
            temoin(&dossier),
            serde_json::to_string_pretty(&converti()).unwrap(),
        )
        .unwrap();
        assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None));
        vider_les_sauvegardes(&dossier);
        assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None));
    }

    #[test]
    fn une_reprise_notee_par_l_appli_survit_au_menage() {
        let (_t, dossier) = dossier_neuf();
        noter(&dossier, converti()).unwrap().unwrap();
        vider_les_sauvegardes(&dossier);
        assert_eq!(noter(&dossier, converti()), Ok(None));
        assert!(bilan(&dossier).is_some(), "le rangement reste possible");
    }

    #[test]
    fn un_temoin_abime_reste_celui_d_une_reprise_faite() {
        for abime in [&b""[..], b"{ pas du json", b"[]", &[0xff, 0xfe, 0x00]] {
            let (_t, dossier, ancien) = ancien_avec_une_note();
            fs::write(temoin(&dossier), abime).unwrap();
            assert_eq!(une_fois(&dossier, &ancien, jamais), Ok(None), "{abime:?}");
            assert_eq!(fs::read(temoin(&dossier)).unwrap(), abime, "laissé tel quel");
            assert!(bilan(&dossier).is_some(), "le rangement reste possible");
        }
    }

    /// Le PC s'éteint pendant que l'appli reprend : la note est reprise, le reste ne l'est pas.
    fn couper_la_reprise(dossier: &Dossier, ancien: &Path) {
        let coupure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            une_fois(dossier, ancien, |copie, dossier, bilan| {
                reprendre_la_note(copie, dossier, bilan);
                panic!("coupée en route");
            })
        }));
        assert!(coupure.is_err());
    }

    #[test]
    fn une_reprise_coupee_en_route_n_est_pas_recommencee_et_se_dit() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        couper_la_reprise(&dossier, &ancien);
        let message = au_lancement(&dossier, &ancien, &[], jamais).expect("l'utilisateur doit le savoir");
        let bilan = bilan(&dossier).unwrap();
        assert!(message.contains(&bilan.copie), "{message}");
        assert!(message.contains("la fin n'a pas été notée"), "{message}");
        assert!(!message.contains("s'ouvre sans elles"), "{message}");
        assert_eq!(
            fs::read_to_string(Path::new(&bilan.copie).join("note.txt")).unwrap(),
            "ancienne",
            "la copie est complète"
        );
        assert!(
            !bilan.repris.is_empty() && !bilan.non_repris.is_empty(),
            "{bilan:?}"
        );
        let lignes = lignes_du_journal(&dossier);
        assert!(lignes[0].contains("sans fin notée"), "{lignes:?}");
    }

    #[test]
    fn une_reprise_coupee_en_route_ne_se_dit_qu_une_fois() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        couper_la_reprise(&dossier, &ancien);
        assert!(au_lancement(&dossier, &ancien, &[], jamais).is_some());
        assert_eq!(au_lancement(&dossier, &ancien, &[], jamais), None);
        // Et le ménage ne la fait pas repartir de zéro non plus.
        vider_les_sauvegardes(&dossier);
        assert_eq!(au_lancement(&dossier, &ancien, &[], jamais), None);
    }

    #[test]
    fn une_reprise_coupee_en_route_attend_un_lancement_ou_elle_se_voit() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        couper_la_reprise(&dossier, &ancien);
        au_lancement_silencieux(&dossier, &ancien, &[], jamais);
        let lignes = lignes_du_journal(&dossier);
        assert!(lignes[0].contains("n'est notée nulle part"), "{lignes:?}");
        assert!(au_lancement(&dossier, &ancien, &[], jamais).is_some());
        // Sans coupure, un lancement silencieux reprend les données comme un autre.
        let (_t, dossier, ancien) = ancien_avec_une_note();
        au_lancement_silencieux(&dossier, &ancien, &[], reprendre_la_note);
        assert_eq!(au_lancement(&dossier, &ancien, &[], jamais), None);
    }

    /// Le PC s'éteint pendant la copie de l'ancien dossier : une moitié reste, avec des fichiers en lecture seule.
    fn couper_la_copie(dossier: &Dossier) -> PathBuf {
        let copie = dossier.sauvegardes().join("reprise-1797000000");
        let coupure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fs::create_dir(&copie).unwrap();
            marquer_en_cours(&copie, || -> io::Result<()> {
                fs::create_dir(copie.join("sous"))?;
                for seul in [copie.join("lu.txt"), copie.join("sous").join("lu.txt")] {
                    fs::write(&seul, "a")?;
                    let mut droits = fs::metadata(&seul)?.permissions();
                    droits.set_readonly(true);
                    fs::set_permissions(&seul, droits)?;
                }
                panic!("coupée en route");
            })
        }));
        assert!(coupure.is_err());
        copie
    }

    #[test]
    fn une_copie_coupee_en_route_est_retiree_puis_refaite() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        let coupee = couper_la_copie(&dossier);
        let bilan = une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        assert!(!coupee.exists(), "la moitié de copie est retirée");
        let copie = Path::new(&bilan.copie);
        assert!(copie.join("note.txt").is_file(), "une copie entière la remplace");
        assert!(!copie.join(COPIE_EN_COURS).exists(), "et ne porte plus la marque");
        let lignes = lignes_du_journal(&dossier);
        assert!(
            lignes
                .iter()
                .any(|l| l.contains("retirée") && l.contains(&coupee.display().to_string())),
            "{lignes:?}"
        );
    }

    /// Sur place, le journal de l'ancienne version est celui du dossier : dire le retrait avant le remplacerait.
    #[test]
    fn sur_place_le_retrait_se_dit_une_fois_l_ancien_journal_repris() {
        let (_t, dossier) = dossier_neuf();
        couper_la_copie(&dossier);
        let ancien_journal = dossier.racine().join(FICHIER_JOURNAL);
        fs::write(&ancien_journal, "d'un autre format").unwrap();
        let racine = dossier.racine().to_path_buf();
        une_fois(&dossier, &racine, |copie, _, _| {
            for journal in [&ancien_journal, &copie.join(FICHIER_JOURNAL)] {
                assert_eq!(fs::read_to_string(journal).unwrap(), "d'un autre format");
            }
        })
        .unwrap()
        .unwrap();
        let lignes = lignes_du_journal(&dossier);
        assert!(lignes.iter().any(|l| l.contains("est retirée")), "{lignes:?}");
    }

    /// Rien ne dit qu'elles sont incomplètes, ni que la reprise les a écrites : la copie d'un socle d'avant dont le
    /// témoin a été effacé, un dossier que l'appli nomme pareil.
    #[test]
    fn une_copie_sans_marque_n_est_jamais_retiree() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        let gardes =
            ["reprise-1766400000", "reprise-souvenirs-0.27"].map(|nom| dossier.sauvegardes().join(nom));
        for garde in &gardes {
            fs::create_dir(garde).unwrap();
            fs::write(garde.join("a.txt"), "a").unwrap();
        }
        une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        for garde in &gardes {
            assert!(garde.join("a.txt").is_file(), "{}", garde.display());
        }
    }

    #[cfg(windows)]
    #[test]
    fn une_copie_qu_un_autre_processus_ecrit_encore_n_est_pas_retiree() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        let copie = couper_la_copie(&dossier);
        // Tenue, comme par le processus qui la remplit.
        let _tenue = tenir(&copie.join(COPIE_EN_COURS));
        une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        assert!(copie.join("sous").join("lu.txt").is_file());
    }

    /// Un fichier tenu dans la moitié de copie : elle ne part pas en entier. La reprise se fait quand même, la moitié
    /// reste reconnaissable, et le journal dit où elle est.
    #[cfg(windows)]
    #[test]
    fn une_copie_coupee_qui_ne_part_pas_garde_sa_marque_et_se_dit() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        let coupee = couper_la_copie(&dossier);
        let _tenu = tenir(&coupee.join("sous").join("lu.txt"));
        let bilan = une_fois(&dossier, &ancien, reprendre_la_note).unwrap().unwrap();
        assert_eq!(bilan.repris, ["la note"]);
        assert!(coupee.join(COPIE_EN_COURS).is_file());
        let lignes = lignes_du_journal(&dossier);
        assert!(
            lignes.iter().any(|l| l.contains("n'a pas pu être retirée")),
            "{lignes:?}"
        );
    }

    /// L'ancien dossier a disparu entre-temps : la moitié de copie est peut-être tout ce qui en reste.
    #[test]
    fn sans_l_ancien_dossier_la_copie_coupee_reste_et_se_dit() {
        let (temp, dossier) = dossier_neuf();
        let coupee = couper_la_copie(&dossier);
        let disparu = temp.path().join("ancien");
        let bilan = une_fois(&dossier, &disparu, jamais).unwrap().unwrap();
        assert_eq!(
            bilan.copie,
            coupee.display().to_string(),
            "l'assistant dit où elle est"
        );
        assert!(bilan.repris.is_empty());
        assert!(bilan.non_repris[0].contains("n'est plus là"), "{bilan:?}");
        assert_eq!(une_fois(&dossier, &disparu, jamais), Ok(None));
        assert!(coupee.join("sous").join("lu.txt").is_file());
    }

    /// Un retour à la version d'avant : son socle ne connaît pas une reprise commencée, et ne doit pas la rejouer.
    #[test]
    fn un_socle_d_avant_lit_une_reprise_commencee_comme_faite() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        couper_la_reprise(&dossier, &ancien);
        // La lecture du socle 2.19.0.
        let texte = fs::read_to_string(temoin(&dossier)).expect("le témoin est écrit avant la reprise");
        let lu: Bilan = serde_json::from_str(&texte).unwrap();
        assert!(!lu.copie.is_empty());
    }

    /// Tient un fichier ouvert sans partage, comme un antivirus : personne ne le lit, ne l'écrit ni ne le remplace.
    #[cfg(windows)]
    fn tenir(fichier: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(fichier)
            .unwrap_or_else(|e| panic!("{} : {e}", fichier.display()))
    }

    #[cfg(windows)]
    #[test]
    fn un_temoin_tenu_ne_rejoue_rien_et_ne_dit_pas_que_les_donnees_manquent() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        fs::write(
            temoin(&dossier),
            serde_json::to_string_pretty(&converti()).unwrap(),
        )
        .unwrap();
        let tenu = tenir(&temoin(&dossier));
        assert_eq!(au_lancement(&dossier, &ancien, &[], jamais), None);
        let lignes = lignes_du_journal(&dossier);
        assert!(lignes.iter().any(|l| l.contains(TEMOIN)), "{lignes:?}");
        drop(tenu);
        assert_eq!(bilan(&dossier), Some(converti()), "le témoin n'a pas changé");
    }

    /// Sans témoin, et sans pouvoir lire la trace, rien ne dit si la reprise a eu lieu.
    #[cfg(windows)]
    #[test]
    fn des_reglages_tenus_sans_temoin_reportent_la_reprise() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        fs::write(dossier.reglages(), "{}").unwrap();
        let tenus = tenir(&dossier.reglages());
        let message = au_lancement(&dossier, &ancien, &[], jamais).unwrap();
        assert!(message.contains("s'ouvre sans elles"), "{message}");
        drop(tenus);
        assert_eq!(au_lancement(&dossier, &ancien, &[], reprendre_la_note), None);
        assert!(dossier.racine().join("note.txt").is_file(), "reprise cette fois");
    }

    /// Interdit, ou permet de nouveau, de créer un fichier dans `sauvegardes\` même. Ses sous-dossiers ne changent pas :
    /// l'ancien dossier s'y copie, mais le témoin ne s'écrit pas.
    #[cfg(windows)]
    fn fermer_les_sauvegardes(dossier: &Dossier, fermer: bool) {
        let droits: [&str; 2] = if fermer {
            ["/deny", "*S-1-1-0:(WD)"]
        } else {
            ["/remove:d", "*S-1-1-0"]
        };
        let sortie = std::process::Command::new("icacls")
            .arg(dossier.sauvegardes())
            .args(droits)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
    }

    #[cfg(windows)]
    #[test]
    fn sans_temoin_la_reprise_ne_commence_pas() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        fermer_les_sauvegardes(&dossier, true);
        let message = au_lancement(&dossier, &ancien, &[], |_, _, _| {
            panic!("la reprise commence sans témoin")
        })
        .unwrap();
        assert!(message.contains("témoin"), "{message}");
        assert!(message.contains("s'ouvre sans elles"), "{message}");
        let restes = fs::read_dir(dossier.sauvegardes()).unwrap().count();
        assert_eq!(restes, 0, "aucune copie ne reste");
        // La cause levée, le lancement suivant la retente, comme le message le dit.
        fermer_les_sauvegardes(&dossier, false);
        assert_eq!(au_lancement(&dossier, &ancien, &[], reprendre_la_note), None);
        assert!(dossier.racine().join("note.txt").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn sans_rien_a_reprendre_un_temoin_qui_ne_s_ecrit_pas_n_alarme_pas() {
        let (temp, dossier) = dossier_neuf();
        fermer_les_sauvegardes(&dossier, true);
        let absent = temp.path().join("absent");
        assert_eq!(au_lancement(&dossier, &absent, &[], jamais), None);
        fermer_les_sauvegardes(&dossier, false);
    }

    /// La reprise est faite, mais son bilan ne s'écrit pas : l'appli ne s'ouvre pas « sans elles ».
    #[cfg(windows)]
    #[test]
    fn une_fin_qui_ne_se_note_pas_ne_dit_pas_que_les_donnees_manquent() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        let mut tenu = None;
        let message = au_lancement(&dossier, &ancien, &[], |copie, dossier, bilan| {
            tenu = Some(tenir(&temoin(dossier)));
            reprendre_la_note(copie, dossier, bilan);
        });
        assert_eq!(message, None);
        drop(tenu);
        assert_eq!(au_lancement(&dossier, &ancien, &[], jamais), None);
    }

    /// Ni le témoin ni la trace : la reprise paraît coupée au lancement suivant, et ne se rejoue pas.
    #[cfg(windows)]
    #[test]
    fn une_fin_que_rien_ne_note_se_dit_au_lancement_suivant_sans_rejouer() {
        let (_t, dossier, ancien) = ancien_avec_une_note();
        fs::write(dossier.reglages(), "{}").unwrap();
        let mut tenus = Vec::new();
        let message = au_lancement(&dossier, &ancien, &[], |copie, dossier, bilan| {
            tenus.push(tenir(&temoin(dossier)));
            tenus.push(tenir(&dossier.reglages()));
            reprendre_la_note(copie, dossier, bilan);
        });
        assert_eq!(message, None);
        drop(tenus);
        let message = au_lancement(&dossier, &ancien, &[], jamais).unwrap();
        assert!(message.contains("la fin n'a pas été notée"), "{message}");
    }

    #[test]
    fn un_ancien_dossier_qui_contient_le_dossier_de_donnees_ne_boucle_pas() {
        let temp = tempfile::tempdir().unwrap();
        let ancien = temp.path().join("ancien");
        let dossier = Dossier::a(ancien.join("donnees"));
        dossier.preparer().unwrap();
        fs::write(ancien.join("config.ini"), "a=1").unwrap();
        let bilan = une_fois(&dossier, &ancien, |copie, _, _| {
            assert!(copie.join("config.ini").is_file());
            assert!(!copie.join("donnees").exists());
        })
        .unwrap()
        .unwrap();
        assert!(!bilan.copie.is_empty());
    }

    #[test]
    fn est_dans_compare_des_dossiers_entiers() {
        assert!(est_dans(r"c:\a\b", r"c:\a"));
        assert!(est_dans(r"c:\a", r"c:\a"));
        assert!(!est_dans(r"c:\ab", r"c:\a"));
        assert!(!est_dans(r"c:\a", r"c:\a\b"));
    }

    #[test]
    fn sans_ancien_dossier_le_bilan_est_vide() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let bilan = une_fois(&dossier, &temp.path().join("absent"), |_, _, _| {
            panic!("rien à reprendre")
        })
        .unwrap()
        .unwrap();
        assert!(bilan.copie.is_empty() && bilan.repris.is_empty());
    }
}

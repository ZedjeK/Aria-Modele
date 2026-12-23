//! Sauvegardes : une copie datée de chaque fichier de l'utilisateur, faite avant de le modifier, dans
//! `sauvegardes\` du dossier de données. Rien n'est jamais écrasé ici ; restaurer, c'est recopier. Une seule suppression
//! existe, à la demande de l'appli : [`elaguer`], qui ne garde que les copies les plus récentes d'un fichier qu'elle
//! réécrit souvent.
//!
//! `sauvegardes\index.json` note d'où vient chaque copie : c'est ce qui permet de la restaurer. Une restauration
//! commence par sauvegarder l'état actuel, puis remet l'ancien : elle ne supprime rien. Abîmé, ce registre est mis de
//! côté une fois (`index.illisible.json`) avant de repartir de zéro ; les copies, elles, restent.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde::Serialize;

use time::OffsetDateTime;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

use crate::{Dossier, Erreur, donnees, journal, presence, reprise};

/// Le registre des copies : nom de la copie → chemin d'origine.
pub const INDEX: &str = "index.json";

/// Le nom sous lequel un registre abîmé est mis de côté.
const INDEX_ILLISIBLE: &str = "index.illisible.json";

/// Le registre, valeur par valeur : celle qui n'est pas un chemin (écrite par une version plus récente, ou à la main)
/// reste telle quelle, et ne fait pas perdre les autres.
type Index = serde_json::Map<String, serde_json::Value>;

/// Deux sauvegardes en même temps n'écrivent pas le registre l'une sur l'autre.
static VERROU: Mutex<()> = Mutex::new(());

/// L'horodatage en tête du nom d'une sauvegarde : `2026-11-21_19-05-00`.
const FORME_HORODATAGE: &[BorrowedFormatItem<'static>] =
    format_description!("[year]-[month]-[day]_[hour]-[minute]-[second]");

/// Copie le fichier avant sa modification et renvoie le chemin de la copie.
///
/// # Errors
/// Une erreur si la copie échoue : sans sauvegarde, la modification ne doit pas avoir lieu.
pub fn sauvegarder(dossier: &Dossier, fichier: &Path) -> Result<PathBuf, Erreur> {
    let copie = sauvegarder_a(&dossier.sauvegardes(), fichier, crate::maintenant())?;
    noter_origine(&dossier.sauvegardes(), &copie, fichier);
    Ok(copie)
}

/// Ne garde que les `garder` copies les plus récentes d'un fichier de l'utilisateur : les autres sont supprimées, avec
/// leur ligne du registre. Pour une appli qui réécrit souvent le même fichier ; sans cet appel, rien n'est supprimé. Seules
/// les copies que le registre rattache à ce fichier sont concernées : une copie d'origine inconnue ou d'un autre fichier
/// reste. Renvoie le nombre de copies retirées. Une suppression qui échoue n'est pas une erreur : la copie sera reprise la
/// fois suivante.
pub fn elaguer(dossier: &Dossier, origine: &Path, garder: NonZeroUsize) -> usize {
    let racine = dossier.sauvegardes();
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let mut index = lire_index(&racine);
    let complet = fs::canonicalize(origine).unwrap_or_else(|_| origine.to_path_buf());
    // Deux chemins canonisés, comparés sans tenir compte de la casse, comme Windows.
    let cle = |chemin: &Path| chemin.to_string_lossy().to_lowercase();
    let voulu = cle(&complet);
    let mut copies: Vec<(String, SystemTime)> = index
        .keys()
        .filter(|nom| nom_de_copie(nom) && origine_de(&index, nom).is_some_and(|o| cle(o) == voulu))
        .filter_map(|nom| {
            let infos = fs::metadata(racine.join(nom)).ok()?;
            let ecrite = infos.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            infos.is_file().then(|| (nom.clone(), ecrite))
        })
        .collect();
    // La plus récente d'abord : le nom commence par la date à la seconde, l'heure d'écriture départage la même seconde.
    copies.sort_by(|(a, ecrite_a), (b, ecrite_b)| {
        horodatage_de(b)
            .cmp(horodatage_de(a))
            .then(ecrite_b.cmp(ecrite_a))
    });
    let mut retirees = 0;
    for (nom, _) in copies.into_iter().skip(garder.get()) {
        if fs::remove_file(racine.join(&nom)).is_ok() {
            index.remove(&nom);
            retirees += 1;
        }
    }
    if retirees > 0
        && let Ok(texte) = serde_json::to_string_pretty(&index)
    {
        // Un registre qui ne s'écrit pas garde des lignes de copies disparues : `lister` part des fichiers, elles ne se
        // voient pas.
        let _ = donnees::ecrire_entier(&racine.join(INDEX), texte.as_bytes());
    }
    retirees
}

/// Un nom simple de `sauvegardes\`, jamais un chemin ni un fichier que le socle pose là pour lui-même : le registre, le
/// témoin de la reprise, un reste d'écriture coupée.
fn nom_de_copie(nom: &str) -> bool {
    Path::new(nom).file_name().is_some_and(|n| n == nom)
        && ![INDEX, INDEX_ILLISIBLE, reprise::TEMOIN].contains(&nom)
        && !donnees::est_provisoire(nom)
}

/// La date en tête du nom d'une copie (`2026-11-21_19-05-00`).
fn horodatage_de(nom: &str) -> &str {
    nom.get(..19).unwrap_or(nom)
}

/// Une copie, telle que le journal la nomme : sa date, qui la fait retrouver dans la liste des sauvegardes. La suite de
/// son nom est celui du fichier, que l'utilisateur a choisi : le journal ne le donne pas (décision 0022).
pub(crate) fn nom_au_journal(copie: &Path) -> String {
    let nom = copie.file_name().unwrap_or_default().to_string_lossy();
    nom.get(..19)
        .filter(|debut| est_un_horodatage(debut))
        .map_or_else(|| "sans date".to_owned(), |date| format!("{date}_…"))
}

/// Des chiffres et des traits, aux places de [`FORME_HORODATAGE`]. Une copie que le socle n'a pas nommée commence
/// autrement : par le nom du fichier.
fn est_un_horodatage(texte: &str) -> bool {
    const PLACES: &[u8] = b"0000-00-00_00-00-00";
    texte.len() == PLACES.len()
        && texte.bytes().zip(PLACES).all(|(lu, &place)| {
            if place == b'0' {
                lu.is_ascii_digit()
            } else {
                lu == place
            }
        })
}

/// Un fichier restauré, tel que le journal le nomme. Seul `reglages.json` garde son nom : l'utilisateur ne l'a pas
/// choisi, et un retour à d'anciens réglages explique souvent ce qu'un signalement décrit (décision 0022).
fn fichier_au_journal(dossier: &Dossier, fichier: &Path) -> &'static str {
    // Les vrais chemins : le registre garde celui du fichier sous une autre forme.
    match (fs::canonicalize(fichier), fs::canonicalize(dossier.reglages())) {
        (Ok(fichier), Ok(reglages)) if fichier == reglages => donnees::FICHIER_REGLAGES,
        _ => "un fichier",
    }
}

/// Le registre des copies ; vide s'il manque ou ne se lit pas.
fn lire_index(dossier: &Path) -> Index {
    donnees::lire_registre(&dossier.join(INDEX), None).unwrap_or_default()
}

/// Le fichier d'où vient une copie, si le registre le sait.
fn origine_de<'a>(index: &'a Index, nom: &str) -> Option<&'a Path> {
    index.get(nom)?.as_str().map(Path::new)
}

/// Note d'où vient une copie. Un registre qui ne se lit pas ou ne s'écrit pas ne fait pas échouer la sauvegarde : la
/// copie existe, elle ne pourra seulement pas se restaurer d'un clic.
fn noter_origine(dossier: &Path, copie: &Path, origine: &Path) {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(nom) = copie.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return;
    };
    let complet = fs::canonicalize(origine).unwrap_or_else(|_| origine.to_path_buf());
    let Ok(complet) = serde_json::to_value(complet) else {
        return;
    };
    let registre = dossier.join(INDEX);
    let Ok(mut index) = donnees::lire_registre::<Index>(&registre, Some(INDEX_ILLISIBLE)) else {
        return;
    };
    index.insert(nom, complet);
    if let Ok(texte) = serde_json::to_string_pretty(&index) {
        let _ = donnees::ecrire_entier(&registre, texte.as_bytes());
    }
}

/// Une copie, telle que l'interface la montre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sauvegarde {
    /// Le nom de la copie dans `sauvegardes\`.
    pub nom: String,
    /// Le fichier d'où elle vient ; `None` si le registre ne le sait pas (copie d'une ancienne version).
    pub origine: Option<String>,
    pub taille: u64,
    /// Ce dont il s'agit, quand l'appli sait le lire dans la copie ([`titrer`]).
    pub titre: Option<String>,
}

/// Le titre d'une copie, lu par l'appli (`Appli::titre_de_sauvegarde`) : elle reçoit le fichier d'où vient la copie,
/// puis le contenu de la copie. `None` : rien à montrer.
pub type LireTitre = fn(&Path, &[u8]) -> Option<String>;

/// Ce que les titres font lire à chaque ouverture de la page, en octets : une copie plus grosse, et les copies qui ne
/// tiennent plus dans le total, restent sans titre.
#[derive(Clone, Copy)]
struct Lectures {
    copie: u64,
    total: u64,
}

const LECTURES: Lectures = Lectures {
    copie: 8 * 1024 * 1024,
    total: 64 * 1024 * 1024,
};

/// Le plus long titre montré, en caractères.
const TITRE_MAX: usize = 120;

/// Les copies, la plus récente d'abord (leur nom commence par la date). Les versions gardées du programme
/// (`sauvegardes\versions\`), les dossiers et les fichiers du socle lui-même ne sont pas listés.
pub fn lister(dossier: &Dossier) -> Vec<Sauvegarde> {
    let racine = dossier.sauvegardes();
    let index = lire_index(&racine);
    let Ok(entrees) = fs::read_dir(&racine) else {
        return Vec::new();
    };
    let mut copies: Vec<Sauvegarde> = entrees
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|nom| nom_de_copie(nom))
        .map(|nom| Sauvegarde {
            taille: fs::metadata(racine.join(&nom)).map(|m| m.len()).unwrap_or(0),
            origine: origine_de(&index, &nom).map(donnees::chemin_lisible),
            titre: None,
            nom,
        })
        .collect();
    copies.sort_by(|a, b| b.nom.cmp(&a.nom));
    copies
}

/// Donne leur titre aux copies que l'appli sait lire, dans l'ordre reçu : une conversation gardée sous un numéro se
/// reconnaît dans la liste. Une copie d'origine inconnue reste sans titre. Le texte vient de l'utilisateur : il se montre
/// sur la page, et ne va ni au journal ni dans le diagnostic (décision 0022).
pub fn titrer(dossier: &Dossier, copies: &mut [Sauvegarde], lire: LireTitre) {
    titrer_dans(&dossier.sauvegardes(), copies, lire, LECTURES);
}

fn titrer_dans(racine: &Path, copies: &mut [Sauvegarde], lire: LireTitre, limites: Lectures) {
    let mut reste = limites.total;
    for copie in copies {
        let Some(origine) = &copie.origine else { continue };
        let max = limites.copie.min(reste);
        if copie.taille > max {
            continue;
        }
        let Some(contenu) = contenu_borne(&racine.join(&copie.nom), max) else {
            continue;
        };
        reste = reste.saturating_sub(copie.taille);
        copie.titre = lire(Path::new(origine), &contenu)
            .map(|titre| presence::couper(presence::une_ligne(&titre), TITRE_MAX))
            .filter(|titre| !titre.is_empty());
    }
}

/// Le contenu d'un fichier, s'il se lit et ne dépasse pas `max` octets.
fn contenu_borne(chemin: &Path, max: u64) -> Option<Vec<u8>> {
    let mut contenu = Vec::new();
    let lus = fs::File::open(chemin)
        .and_then(|f| f.take(max.saturating_add(1)).read_to_end(&mut contenu))
        .ok()?;
    u64::try_from(lus).is_ok_and(|n| n <= max).then_some(contenu)
}

/// Ce qu'une restauration changerait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparaison {
    /// La copie et l'état actuel se lisent tous deux en JSON : `differences` est complète.
    pub json: bool,
    /// Champ par champ : `avant` est l'état actuel, `apres` celui qu'apporterait la restauration.
    pub differences: Vec<crate::differences::Difference>,
}

/// La copie `nom` et le fichier d'origine, s'ils sont tous deux connus et lisibles.
fn copie_et_origine(dossier: &Dossier, nom: &str) -> Result<(PathBuf, PathBuf), String> {
    let racine = dossier.sauvegardes();
    let copie = racine.join(nom);
    if !nom_de_copie(nom) || !copie.is_file() {
        return Err(format!("« {nom} » n'est pas une sauvegarde"));
    }
    let index: Index = donnees::lire_registre(&racine.join(INDEX), None).map_err(|e| {
        format!("le registre des sauvegardes ne se lit pas pour l'instant ({e}) : réessaie un peu plus tard")
    })?;
    let origine = origine_de(&index, nom)
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("on ne sait pas d'où vient « {nom} » : restaure-la à la main"))?;
    Ok((copie, origine))
}

/// Ce que la restauration de `nom` changerait, pour un fichier JSON : l'état actuel (absent si le fichier
/// n'existe plus) comparé à la copie. Pour un autre fichier, `json` est faux et la liste vide.
///
/// # Errors
/// Un nom qui n'est pas une copie de `sauvegardes\`, ou une origine inconnue.
pub fn comparer(dossier: &Dossier, nom: &str) -> Result<Comparaison, String> {
    let (copie, origine) = copie_et_origine(dossier, nom)?;
    let lire = |chemin: &Path| -> Option<serde_json::Value> {
        serde_json::from_str(&fs::read_to_string(chemin).ok()?).ok()
    };
    let Some(ancienne) = lire(&copie) else {
        return Ok(Comparaison {
            json: false,
            differences: Vec::new(),
        });
    };
    let actuelle = if origine.is_file() {
        match lire(&origine) {
            Some(valeur) => valeur,
            None => {
                return Ok(Comparaison {
                    json: false,
                    differences: Vec::new(),
                });
            }
        }
    } else {
        serde_json::Value::Object(serde_json::Map::new())
    };
    Ok(Comparaison {
        json: true,
        differences: crate::differences::entre(&actuelle, &ancienne),
    })
}

/// Remet la copie `nom` à sa place d'origine : l'état actuel est d'abord sauvegardé (s'il existe), puis la copie
/// est recopiée ; le fichier garde ses droits. Rien n'est supprimé. Renvoie le fichier restauré.
///
/// # Errors
/// Un nom qui n'est pas une copie de `sauvegardes\`, une origine inconnue, ou une copie qui échoue ; l'état actuel
/// n'a alors pas changé.
pub fn restaurer(dossier: &Dossier, nom: &str) -> Result<PathBuf, String> {
    let (copie, origine) = copie_et_origine(dossier, nom)?;
    let _tour = donnees::un_document_a_la_fois();
    if origine.is_file() {
        sauvegarder(dossier, &origine)
            .map_err(|e| format!("l'état actuel n'a pas pu être sauvegardé : {e}"))?;
    }
    let contenu = fs::read(&copie).map_err(|e| format!("la sauvegarde ne se lit pas : {e}"))?;
    if let Some(parent) = origine.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{} : {e}", donnees::chemin_lisible(parent)))?;
    }
    donnees::reecrire_a_sa_place(dossier, &origine, &contenu).map_err(|e| e.to_string())?;
    journal::consigner(
        dossier,
        "restauration",
        &format!(
            "{} remis depuis la sauvegarde {}",
            fichier_au_journal(dossier, &origine),
            nom_au_journal(&copie)
        ),
    );
    Ok(origine)
}

/// [`sauvegarder`], dans un dossier et à une date donnés (tests).
///
/// # Errors
/// [`Erreur::AbsentASauvegarder`] si le fichier n'existe pas, [`Erreur::Fichier`] si la copie échoue.
pub fn sauvegarder_a(dossier: &Path, fichier: &Path, quand: OffsetDateTime) -> Result<PathBuf, Erreur> {
    if !fichier.is_file() {
        return Err(Erreur::AbsentASauvegarder(fichier.to_path_buf()));
    }
    fs::create_dir_all(dossier).map_err(|e| Erreur::fichier("création de", dossier, e))?;
    let nom = fichier
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // La forme ne demande que des champs qu'une date a toujours : le formatage ne peut pas échouer.
    let horodatage = quand.format(FORME_HORODATAGE).unwrap_or_default();
    let (base, extension) = match nom.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (b.to_owned(), format!(".{e}")),
        _ => (nom.clone(), String::new()),
    };
    // Deux sauvegardes du même fichier dans la même seconde : un suffixe, jamais un écrasement.
    for n in 1u32.. {
        let suffixe = if n == 1 { String::new() } else { format!("_{n}") };
        let cible = dossier.join(nom_de_la_copie(&horodatage, &base, &suffixe, &extension));
        match copier_sans_ecraser(fichier, &cible) {
            Ok(()) => return Ok(cible),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Erreur::fichier("sauvegarde vers", cible, e)),
        }
    }
    unreachable!("la boucle ne se termine que par un retour")
}

/// Le plus long nom de fichier que Windows accepte, en unités UTF-16.
const NOM_MAX: usize = 255;

/// Le nom d'une copie : la date, puis le nom du fichier. Trop long avec elle, c'est ce nom qui se raccourcit : la date,
/// le numéro et l'extension restent, et le registre garde l'origine en entier.
fn nom_de_la_copie(horodatage: &str, base: &str, suffixe: &str, extension: &str) -> String {
    let unites = |texte: &str| texte.encode_utf16().count();
    let place = NOM_MAX.saturating_sub(unites(horodatage) + 1 + unites(suffixe));
    let extension = debut(extension, place);
    let base = debut(base, place.saturating_sub(unites(extension)));
    let nom = format!("{horodatage}_{base}{suffixe}{extension}");
    // Un nom coupé juste après une espace ou un point : Windows l'écrirait sans, et le registre ne le retrouverait pas.
    nom.trim_end_matches([' ', '.']).to_owned()
}

/// Le début d'un texte : `place` unités UTF-16 au plus, sans couper un caractère en deux.
fn debut(texte: &str, place: usize) -> &str {
    let mut prises = 0;
    for (position, caractere) in texte.char_indices() {
        prises += caractere.len_utf16();
        if prises > place {
            return texte.get(..position).unwrap_or_default();
        }
    }
    texte
}

/// Copie seulement si la cible n'existe pas encore, sans course possible entre le test et la création. Un échec ne
/// laisse rien : une copie vide ou coupée passerait pour une sauvegarde.
fn copier_sans_ecraser(source: &Path, cible: &Path) -> io::Result<()> {
    let mut entree = fs::File::open(source)?;
    let mut sortie = OpenOptions::new().write(true).create_new(true).open(cible)?;
    let copie = io::copy(&mut entree, &mut sortie).and_then(|_| sortie.sync_all());
    drop(sortie);
    if copie.is_err() {
        // Créée ici, à l'instant : elle est à nous.
        let _ = fs::remove_file(cible);
    }
    copie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> OffsetDateTime {
        time::macros::datetime!(2026-11-21 19:05:00 +1)
    }

    #[test]
    fn la_copie_est_datee_et_identique() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("hosts.txt");
        fs::write(&fichier, "127.0.0.1 localhost").unwrap();
        let copie = sauvegarder_a(&temp.path().join("sauvegardes"), &fichier, date()).unwrap();
        assert!(
            copie.ends_with("2026-11-21_19-05-00_hosts.txt"),
            "{}",
            copie.display()
        );
        assert_eq!(fs::read(&copie).unwrap(), fs::read(&fichier).unwrap());
    }

    /// Une copie à la date donnée, notée au registre comme le fait [`sauvegarder`].
    fn copie_au(dossier: &Dossier, fichier: &Path, jour: u8) -> PathBuf {
        let quand = date().replace_day(jour).unwrap();
        let copie = sauvegarder_a(&dossier.sauvegardes(), fichier, quand).unwrap();
        noter_origine(&dossier.sauvegardes(), &copie, fichier);
        copie
    }

    #[test]
    fn elaguer_garde_les_plus_recentes_de_ce_fichier_seulement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let notes = temp.path().join("notes.md");
        let autre = temp.path().join("autre.md");
        fs::write(&notes, "n").unwrap();
        fs::write(&autre, "a").unwrap();
        let copies: Vec<PathBuf> = (1..=5).map(|jour| copie_au(&dossier, &notes, jour)).collect();
        let voisine = copie_au(&dossier, &autre, 1);
        let inconnue = dossier.sauvegardes().join("2026-11-01_00-00-00_notes.md");
        fs::write(&inconnue, "copie d'une ancienne version").unwrap();

        assert_eq!(elaguer(&dossier, &notes, NonZeroUsize::new(2).unwrap()), 3);
        assert!(copies[..3].iter().all(|c| !c.exists()));
        assert!(copies[3..].iter().all(|c| c.exists()));
        assert!(voisine.exists());
        assert!(inconnue.exists());
        // Le registre ne garde pas de ligne pour une copie retirée.
        assert_eq!(lire_index(&dossier.sauvegardes()).len(), 3);
        assert_eq!(elaguer(&dossier, &notes, NonZeroUsize::new(2).unwrap()), 0);
    }

    #[test]
    fn elaguer_sans_registre_ne_supprime_rien() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let notes = temp.path().join("notes.md");
        fs::write(&notes, "n").unwrap();
        let copie = sauvegarder_a(&dossier.sauvegardes(), &notes, date()).unwrap();
        assert_eq!(elaguer(&dossier, &notes, NonZeroUsize::MIN), 0);
        assert!(copie.exists());
    }

    #[test]
    fn deux_copies_dans_la_meme_seconde_ne_s_ecrasent_pas() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("a.json");
        fs::write(&fichier, "1").unwrap();
        let dossier = temp.path().join("sauvegardes");
        let premiere = sauvegarder_a(&dossier, &fichier, date()).unwrap();
        fs::write(&fichier, "2").unwrap();
        let seconde = sauvegarder_a(&dossier, &fichier, date()).unwrap();
        assert!(
            seconde.ends_with("2026-11-21_19-05-00_a_2.json"),
            "{}",
            seconde.display()
        );
        assert_eq!(fs::read_to_string(premiere).unwrap(), "1");
        assert_eq!(fs::read_to_string(seconde).unwrap(), "2");
    }

    #[test]
    fn un_fichier_absent_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let erreur = sauvegarder_a(temp.path(), &temp.path().join("absent"), date()).unwrap_err();
        assert!(matches!(erreur, Erreur::AbsentASauvegarder(_)));
    }

    #[test]
    fn un_fichier_sans_extension_garde_son_nom() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("hosts");
        fs::write(&fichier, "x").unwrap();
        let copie = sauvegarder_a(&temp.path().join("s"), &fichier, date()).unwrap();
        assert!(
            copie.ends_with("2026-11-21_19-05-00_hosts"),
            "{}",
            copie.display()
        );
    }

    #[test]
    fn une_sauvegarde_se_restaure_apres_une_copie_de_l_etat_actuel() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let fichier = dossier.racine().join("notes.txt");
        fs::write(&fichier, "ancien").unwrap();
        let copie = sauvegarder(&dossier, &fichier).unwrap();
        fs::write(&fichier, "nouveau").unwrap();
        let nom = copie.file_name().unwrap().to_string_lossy().into_owned();
        let liste = lister(&dossier);
        assert_eq!(liste.len(), 1);
        let origine = liste[0].origine.as_deref().unwrap();
        assert!(origine.ends_with("notes.txt"));
        // Le registre garde le chemin complet, que Windows préfixe de `\\?\` ; l'utilisateur lit le sien.
        assert!(!origine.starts_with(r"\\?\"), "{origine}");
        restaurer(&dossier, &nom).unwrap();
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "ancien");
        // L'état d'avant la restauration est gardé : deux copies, aucune perdue.
        let apres = lister(&dossier);
        assert_eq!(apres.len(), 2);
        let contenus: Vec<String> = apres
            .iter()
            .map(|s| fs::read_to_string(dossier.sauvegardes().join(&s.nom)).unwrap())
            .collect();
        assert!(contenus.contains(&"nouveau".to_owned()));
        assert!(contenus.contains(&"ancien".to_owned()));
    }

    #[cfg(windows)]
    #[test]
    fn un_document_restaure_garde_ce_qui_lui_est_propre() {
        use crate::donnees::document::essais;
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let fichier = temp.path().join("notes.md");
        let propre = essais::creer(&fichier, "ancien");
        let copie = sauvegarder(&dossier, &fichier).unwrap();
        let nom = copie.file_name().unwrap().to_string_lossy().into_owned();
        restaurer(&dossier, &nom).unwrap();
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "ancien");
        assert_eq!(essais::relever(&fichier), propre);
    }

    /// Un dossier de données prêt, et un fichier de l'utilisateur à côté.
    fn dossier_et_notes(contenu: &str) -> (tempfile::TempDir, Dossier, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let notes = temp.path().join("notes.md");
        fs::write(&notes, contenu).unwrap();
        (temp, dossier, notes)
    }

    #[cfg(windows)]
    #[test]
    fn une_source_tenue_ne_laisse_pas_de_copie_vide() {
        let (_temp, dossier, notes) = dossier_et_notes("à garder");
        let tenu = donnees::tenir(&notes).unwrap();
        assert!(sauvegarder(&dossier, &notes).is_err());
        drop(tenu);
        assert_eq!(lister(&dossier), []);
    }

    /// Le fichier s'ouvre, puis sa lecture est refusée : un verrou est posé sur son contenu.
    #[cfg(windows)]
    #[test]
    fn une_copie_coupee_en_route_ne_laisse_rien() {
        let (_temp, dossier, notes) = dossier_et_notes("à garder");
        let verrou = fs::File::open(&notes).unwrap();
        verrou.lock().unwrap();
        assert!(sauvegarder(&dossier, &notes).is_err());
        drop(verrou);
        assert_eq!(lister(&dossier), []);
    }

    #[test]
    fn les_fichiers_du_socle_ne_sont_pas_des_sauvegardes() {
        let (_temp, dossier, notes) = dossier_et_notes("n");
        let copie = sauvegarder(&dossier, &notes).unwrap();
        for nom in ["reprise.json", "index.illisible.json", ".aria-4242-7.tmp"] {
            fs::write(dossier.sauvegardes().join(nom), "{}").unwrap();
            let refus = restaurer(&dossier, nom).unwrap_err();
            assert!(refus.contains("n'est pas une sauvegarde"), "{refus}");
        }
        let noms: Vec<String> = lister(&dossier).into_iter().map(|s| s.nom).collect();
        assert_eq!(noms, [copie.file_name().unwrap().to_string_lossy()]);
    }

    /// Les copies dont le registre connaît l'origine.
    fn avec_origine(dossier: &Dossier) -> usize {
        lister(dossier).iter().filter(|s| s.origine.is_some()).count()
    }

    #[cfg(windows)]
    #[test]
    fn un_registre_tenu_n_est_pas_reecrit() {
        let (_temp, dossier, notes) = dossier_et_notes("n");
        copie_au(&dossier, &notes, 1);
        copie_au(&dossier, &notes, 2);
        let tenu = donnees::tenir(&dossier.sauvegardes().join(INDEX)).unwrap();
        copie_au(&dossier, &notes, 3);
        drop(tenu);
        // La troisième copie existe ; seule son origine manque.
        assert_eq!(lister(&dossier).len(), 3);
        assert_eq!(avec_origine(&dossier), 2);
    }

    #[test]
    fn une_valeur_d_une_autre_forme_n_efface_pas_les_autres_origines() {
        let (_temp, dossier, notes) = dossier_et_notes("n");
        copie_au(&dossier, &notes, 1);
        let index = dossier.sauvegardes().join(INDEX);
        let mut brut: serde_json::Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        let etrangere = serde_json::json!({ "origine": "ailleurs", "empreinte": "abc" });
        brut["2026-11-09_10-00-00_plan.md"] = etrangere.clone();
        fs::write(&index, brut.to_string()).unwrap();
        copie_au(&dossier, &notes, 2);
        assert_eq!(avec_origine(&dossier), 2);
        // Écrite par une version plus récente, peut-être : elle reste telle quelle.
        let relu: serde_json::Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        assert_eq!(relu["2026-11-09_10-00-00_plan.md"], etrangere);
    }

    #[test]
    fn un_registre_abime_est_mis_de_cote_une_seule_fois() {
        let (_temp, dossier, notes) = dossier_et_notes("n");
        let index = dossier.sauvegardes().join(INDEX);
        fs::write(&index, "{ coupé").unwrap();
        copie_au(&dossier, &notes, 1);
        assert_eq!(avec_origine(&dossier), 1);
        fs::write(&index, "abîmé ensuite").unwrap();
        copie_au(&dossier, &notes, 2);
        let cote = dossier.sauvegardes().join("index.illisible.json");
        assert_eq!(fs::read_to_string(cote).unwrap(), "{ coupé");
    }

    #[cfg(windows)]
    #[test]
    fn un_nom_tres_long_se_sauvegarde_et_se_restaure() {
        let (temp, dossier, _) = dossier_et_notes("n");
        // 252 unités UTF-16, dont des caractères qui en prennent deux : Windows en accepte 255, date comprise.
        let long = temp
            .path()
            .join(format!("a{}{}.md", "é".repeat(148), "😀".repeat(50)));
        fs::write(&long, "ancien").unwrap();
        let noms = [1, 1].map(|jour| {
            let copie = copie_au(&dossier, &long, jour);
            copie.file_name().unwrap().to_string_lossy().into_owned()
        });
        assert!(
            noms.iter().all(|n| n.starts_with("2026-11-01_19-05-00_aéé")),
            "{noms:?}"
        );
        assert!(
            noms[0].ends_with("😀.md") && noms[1].ends_with("😀_2.md"),
            "{noms:?}"
        );
        fs::write(&long, "nouveau").unwrap();
        restaurer(&dossier, &noms[1]).unwrap();
        assert_eq!(fs::read_to_string(&long).unwrap(), "ancien");
    }

    #[test]
    fn seul_le_nom_du_fichier_se_raccourcit_et_seulement_s_il_le_faut() {
        let a = |combien: usize| "a".repeat(combien);
        let nom = |base: &str, suffixe: &str, extension: &str| {
            nom_de_la_copie("2026-11-21_19-05-00", base, suffixe, extension)
        };
        let date = "2026-11-21_19-05-00_";
        // Vingt unités pour la date et son trait, trois pour l'extension : 232 tiennent tout juste.
        assert_eq!(nom(&a(232), "", ".md"), format!("{date}{}.md", a(232)));
        assert_eq!(nom(&a(233), "", ".md"), format!("{date}{}.md", a(232)));
        assert_eq!(nom(&a(233), "_12", ".md"), format!("{date}{}_12.md", a(229)));
        // Coupé juste après une espace, sans extension : elle part aussi.
        assert_eq!(
            nom(&format!("{} fin", a(234)), "", ""),
            format!("{date}{}", a(234))
        );
        // Ce qui suit le dernier point n'est pas toujours une extension.
        assert_eq!(nom("1", "", &format!(". {}", a(250))).len(), 255);
    }

    #[test]
    fn restaurer_refuse_ce_qui_n_est_pas_une_sauvegarde() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        fs::write(dossier.sauvegardes().join("orpheline.txt"), "x").unwrap();
        for nom in ["../reglages.json", INDEX, "absente.txt", "orpheline.txt"] {
            assert!(restaurer(&dossier, nom).is_err(), "{nom}");
        }
    }

    #[test]
    fn le_journal_ne_garde_d_une_copie_que_sa_date() {
        let nom = |copie: &str| nom_au_journal(&Path::new("sauvegardes").join(copie));
        assert_eq!(nom("2026-11-21_19-05-00_notes.md"), "2026-11-21_19-05-00_…");
        assert_eq!(nom("2026-11-21_19-05-00"), "2026-11-21_19-05-00_…");
        // Le nom d'un document, même quand il ressemble à une date ; le dernier est coupé au milieu d'une lettre.
        for autre in [
            "notes.md",
            "2026-11-21 chez le médecin.md",
            "2026-11-21_19-05-0x_notes.md",
            "Mes notes de rentrée.md",
        ] {
            assert_eq!(nom(autre), "sans date", "{autre}");
        }
    }

    /// Le diagnostic recopie le journal, et se colle dans un signalement public (décision 0022).
    #[test]
    fn le_journal_ne_nomme_pas_le_document_restaure() {
        let (_temp, dossier, notes) = dossier_et_notes("n");
        let reglages = dossier.reglages();
        fs::write(&reglages, "{}").unwrap();
        // Une copie que le socle n'a pas nommée : elle ne commence pas par une date.
        let sans_date = dossier
            .sauvegardes()
            .join("Lettre au médecin, 21 novembre 2026.md");
        fs::write(&sans_date, "n").unwrap();
        noter_origine(&dossier.sauvegardes(), &sans_date, &notes);
        let copies = [
            copie_au(&dossier, &notes, 1),
            sans_date,
            copie_au(&dossier, &reglages, 2),
        ];
        for copie in &copies {
            restaurer(&dossier, &copie.file_name().unwrap().to_string_lossy()).unwrap();
        }
        let bilans: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
        assert_eq!(
            bilans,
            [
                "un fichier remis depuis la sauvegarde 2026-11-01_19-05-00_…",
                "un fichier remis depuis la sauvegarde sans date",
                "reglages.json remis depuis la sauvegarde 2026-11-02_19-05-00_…",
            ]
        );
    }

    /// Comme une appli le lirait : un champ du JSON, pour les seuls fichiers de son dossier de conversations.
    fn titre_de_conversation(origine: &Path, contenu: &[u8]) -> Option<String> {
        if origine.parent()?.file_name()? != "conversations" {
            return None;
        }
        let lue: serde_json::Value = serde_json::from_slice(contenu).ok()?;
        lue.get("titre")?.as_str().map(str::to_owned)
    }

    fn titres(copies: &[Sauvegarde]) -> Vec<Option<&str>> {
        copies.iter().map(|copie| copie.titre.as_deref()).collect()
    }

    #[test]
    fn l_appli_donne_leur_titre_aux_copies_qu_elle_sait_lire() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let conversation = dossier.racine().join("conversations").join("2.json");
        fs::create_dir_all(conversation.parent().unwrap()).unwrap();
        fs::write(&conversation, r#"{ "titre": "Week-end\n  en Normandie" }"#).unwrap();
        sauvegarder(&dossier, &conversation).unwrap();
        let notes = dossier.racine().join("notes.json");
        fs::write(&notes, r#"{ "titre": "Pas une conversation" }"#).unwrap();
        sauvegarder(&dossier, &notes).unwrap();
        // Une copie dont le registre ne connaît pas l'origine.
        let inconnue = dossier.sauvegardes().join("2020-01-01_10-00-00_1.json");
        fs::write(inconnue, r#"{ "titre": "Origine inconnue" }"#).unwrap();
        // La conversation supprimée, sa copie dit encore laquelle c'était.
        fs::remove_file(&conversation).unwrap();
        let mut copies = lister(&dossier);
        assert_eq!(
            titres(&copies),
            [None, None, None],
            "sans l'appli, rien ne change"
        );
        titrer(&dossier, &mut copies, titre_de_conversation);
        assert_eq!(titres(&copies), [None, Some("Week-end en Normandie"), None]);
    }

    #[test]
    fn les_titres_ne_font_lire_que_des_copies_bornees() {
        let temp = tempfile::tempdir().unwrap();
        let mut copies = ["onze octets", "dix octets", "dix autres", "dix encore"].map(|contenu| {
            fs::write(temp.path().join(contenu), contenu).unwrap();
            Sauvegarde {
                nom: contenu.to_owned(),
                origine: Some("origine".to_owned()),
                taille: u64::try_from(contenu.len()).unwrap(),
                titre: None,
            }
        });
        // La troisième a grossi depuis que sa taille a été lue.
        fs::write(temp.path().join("dix autres"), "bien plus de dix").unwrap();
        let lire: LireTitre = |_, contenu| String::from_utf8(contenu.to_vec()).ok();
        let limites = |total| Lectures { copie: 10, total };
        titrer_dans(temp.path(), &mut copies, lire, limites(100));
        assert_eq!(
            titres(&copies),
            [None, Some("dix octets"), None, Some("dix encore")]
        );
        copies.iter_mut().for_each(|copie| copie.titre = None);
        titrer_dans(temp.path(), &mut copies, lire, limites(19));
        assert_eq!(titres(&copies), [None, Some("dix octets"), None, None]);
    }

    #[test]
    fn un_titre_vide_ne_se_montre_pas_et_un_titre_trop_long_se_coupe() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("copie"), "contenu").unwrap();
        let mut copie = [Sauvegarde {
            nom: "copie".to_owned(),
            origine: Some("origine".to_owned()),
            taille: 7,
            titre: None,
        }];
        titrer_dans(temp.path(), &mut copie, |_, _| Some(" \n ".to_owned()), LECTURES);
        assert_eq!(titres(&copie), [None]);
        titrer_dans(temp.path(), &mut copie, |_, _| Some("é".repeat(500)), LECTURES);
        let titre = copie[0].titre.as_deref().unwrap();
        assert_eq!(titre.chars().count(), TITRE_MAX);
        assert!(titre.ends_with('…'));
    }

    #[test]
    fn la_comparaison_dit_ce_que_la_restauration_changerait() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        dossier.preparer().unwrap();
        let fichier = dossier.racine().join("reglages.json");
        fs::write(&fichier, r#"{ "fond": { "vitesse": "lente" } }"#).unwrap();
        let copie = sauvegarder(&dossier, &fichier).unwrap();
        fs::write(&fichier, r#"{ "fond": { "vitesse": "rapide" } }"#).unwrap();
        let nom = copie.file_name().unwrap().to_string_lossy().into_owned();
        let comparaison = comparer(&dossier, &nom).unwrap();
        assert!(comparaison.json);
        assert_eq!(comparaison.differences.len(), 1);
        assert_eq!(comparaison.differences[0].champ, "fond.vitesse");
        assert_eq!(comparaison.differences[0].avant.as_deref(), Some("rapide"));
        assert_eq!(comparaison.differences[0].apres.as_deref(), Some("lente"));
        // Un fichier qui n'est pas du JSON : pas de comparaison champ par champ.
        let texte = dossier.racine().join("notes.txt");
        fs::write(&texte, "a").unwrap();
        let copie = sauvegarder(&dossier, &texte).unwrap();
        let nom = copie.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!comparer(&dossier, &nom).unwrap().json);
        assert!(comparer(&dossier, "../reglages.json").is_err());
    }
}

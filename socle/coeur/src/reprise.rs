//! Reprise des données d'une ancienne version de l'appli (autre dossier, autre format), une seule fois : l'ancien
//! dossier est d'abord copié dans `sauvegardes\reprise-<date>\`, l'appli reprend depuis cette copie, et l'ancien
//! dossier n'est jamais modifié. Ce qui n'a pas pu être repris est noté et dit (contrat, « Reprise des données »).
//!
//! Un ancien dossier qui garde des modèles ou un moteur ne se double pas : l'appli les laisse sur place
//! ([`une_fois_sans`]), et le bilan les nomme. Une appli qui convertit ses données elle-même note ce qu'elle a fait
//! ([`noter`]), sans copie du dossier.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::donnees::{FICHIER_JOURNAL, FICHIER_REGLAGES};
use crate::{Dossier, installation, journal};

/// Le témoin de la reprise, dans `sauvegardes\` : sa présence dit qu'elle a eu lieu.
pub const TEMOIN: &str = "reprise.json";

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
    /// Ce qui n'a pas pu l'être, avec la raison ; puis ce que la copie a laissé sur place ([`une_fois_sans`]).
    pub non_repris: Vec<String>,
}

/// Le bilan de la reprise déjà faite ; `None` si elle n'a pas eu lieu.
pub fn bilan(dossier: &Dossier) -> Option<Bilan> {
    let texte = fs::read_to_string(dossier.sauvegardes().join(TEMOIN)).ok()?;
    serde_json::from_str(&texte).ok()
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
/// Les liens ne sont pas suivis.
pub(crate) fn copier_dossier(de: &Path, vers: &Path, exclus: &[String]) -> io::Result<()> {
    fs::create_dir_all(vers)?;
    let destination = installation::chemin_comparable(vers);
    for entree in fs::read_dir(de)? {
        let entree = entree?;
        let genre = entree.file_type()?;
        let cible = vers.join(entree.file_name());
        if genre.is_dir() {
            let source = installation::chemin_comparable(&entree.path());
            if exclus.contains(&source) || est_dans(&destination, &source) {
                continue;
            }
            copier_dossier(&entree.path(), &cible, exclus)?;
        } else if genre.is_file() && !est_exclu(&entree.path(), exclus) {
            fs::copy(entree.path(), &cible)?;
        }
    }
    Ok(())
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

/// Copie l'ancien dossier dans `copie`, sans les éléments de sa racine nommés dans `sans`, et rend le nom de ceux qui
/// y sont, tel qu'il est sur le disque.
fn copier_sans(dossier: &Dossier, ancien: &Path, copie: &Path, sans: &[&str]) -> io::Result<Vec<String>> {
    let sans: Vec<String> = sans.iter().map(|nom| nom.to_lowercase()).collect();
    let mut ecartes = exclus(dossier, ancien);
    let mut laisses = Vec::new();
    for entree in fs::read_dir(ancien)? {
        let entree = entree?;
        let nom = entree.file_name().to_string_lossy().into_owned();
        if !sans.contains(&nom.to_lowercase()) {
            continue;
        }
        // La copie ne suit pas les liens : en écarter un, sous sa forme canonisée, écarterait sa cible.
        if !entree.file_type()?.is_symlink() {
            ecartes.push(installation::chemin_comparable(&entree.path()));
        }
        laisses.push(nom);
    }
    laisses.sort();
    copier_dossier(ancien, copie, &ecartes)?;
    Ok(laisses)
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
/// `reprendre` reçoit la copie et le dossier de données, et remplit `repris` et `non_repris`.
///
/// `ancien` peut être le dossier de données lui-même (reprise sur place) : la copie laisse alors de côté
/// `sauvegardes\`, `cache\` et `programme\`, que le socle gère. Elle ne recopie jamais le dossier où elle s'écrit.
///
/// # Errors
/// La copie de l'ancien dossier ou l'écriture du témoin échouent : rien n'est repris, aucune copie partielle ne reste,
/// et la reprise sera retentée au prochain lancement.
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
    if bilan(dossier).is_some() {
        return Ok(None);
    }
    let mut bilan = Bilan {
        ancien: ancien.display().to_string(),
        ..Bilan::default()
    };
    if ancien.is_dir() {
        let horodatage = crate::maintenant().unix_timestamp();
        let copie: PathBuf = dossier.sauvegardes().join(format!("reprise-{horodatage}"));
        let laisses = copier_sans(dossier, ancien, &copie, sans).map_err(|e| {
            // Pas de copie à moitié : la reprise est retentée au prochain lancement, et en laisserait une de plus à
            // chaque fois.
            let _ = fs::remove_dir_all(&copie);
            format!("l'ancien dossier n'a pas pu être copié : {e}")
        })?;
        bilan.copie = copie.display().to_string();
        reprendre(&copie, dossier, &mut bilan);
        // Après l'appli, qui peut avoir posé sa propre liste : ce qui n'est pas dans la copie se dit toujours.
        bilan.non_repris.extend(
            laisses
                .iter()
                .map(|nom| format!("« {nom} » : laissé sur place, hors de la copie")),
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
    conclure(dossier, &bilan, &resume)?;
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
/// Le témoin ne s'écrit pas : rien n'est consigné, et l'appli rappelle `noter` au prochain lancement.
pub fn noter(dossier: &Dossier, mut bilan: Bilan) -> Result<Option<Bilan>, String> {
    if self::bilan(dossier).is_some() {
        return Ok(None);
    }
    if bilan.ancien.is_empty() {
        bilan.ancien = dossier.racine().display().to_string();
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
    conclure(dossier, &bilan, &resume)?;
    Ok(Some(bilan))
}

/// Écrit le témoin, puis le journal : `resume`, et une ligne par élément non repris.
fn conclure(dossier: &Dossier, bilan: &Bilan, resume: &str) -> Result<(), String> {
    let texte = serde_json::to_string_pretty(bilan).map_err(|e| e.to_string())?;
    crate::donnees::ecrire_entier(&dossier.sauvegardes().join(TEMOIN), texte.as_bytes())
        .map_err(|e| format!("le témoin de la reprise n'a pas pu être écrit : {e}"))?;
    journal::consigner(dossier, "reprise", resume);
    for ligne in &bilan.non_repris {
        journal::consigner(dossier, "reprise", &format!("non repris : {ligne}"));
    }
    Ok(())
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

    /// La copie ne suit pas les liens. Un lien laissé de côté ne doit pas emporter sa cible, qu'un autre chemin de
    /// l'ancien dossier copie.
    #[cfg(windows)]
    #[test]
    fn laisser_un_lien_n_ecarte_pas_sa_cible() {
        let (_t, dossier, ancien) = ancien_avec_modeles();
        let lien = ancien.join("raccourci");
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&lien)
            .arg(ancien.join("moteurs"))
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
        let bilan = une_fois_sans(&dossier, &ancien, &["raccourci"], |copie, _, _| {
            assert!(copie.join("moteurs").join("serveur.exe").is_file());
            assert!(!copie.join("raccourci").exists());
        })
        .unwrap()
        .unwrap();
        assert_eq!(
            bilan.non_repris,
            ["« raccourci » : laissé sur place, hors de la copie"]
        );
        // Retire la jonction seule, jamais sa cible.
        fs::remove_dir(&lien).unwrap();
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

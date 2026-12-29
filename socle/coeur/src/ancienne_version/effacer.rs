//! Effacer pour de bon ce que [`super::ranger`] a mis de côté : ranger déplace, la place n'est rendue qu'ici.
//!
//! Un seul genre de dossier s'efface : un rangement que le socle a créé lui-même, reconnu à son nom exact dans
//! `sauvegardes\` (`ancienne-version-<date>`). Ni un chemin, ni un lien, ni une autre sauvegarde. L'accord se donne dans
//! l'interface, sur ce qui part et le fait que c'est définitif.
//!
//! Tout ou rien, autant que Windows le permet : le dossier est d'abord renommé, ce que Windows refuse si un de ses
//! fichiers est ouvert, et rien n'est alors effacé. Un fichier seulement chargé en mémoire (un exe ou une DLL que
//! [`Conserve::en_cours`] n'a pas vu tourner) laisse renommer, puis refuse de partir : l'effacement s'arrête en route. Il
//! garde alors ce nom ([`EN_COURS`]), se montre encore, et se reprend.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Genre, NOTE, NOTE_DEMARRAGE, PREFIXE, Reste, lances_depuis, systeme, taille, verrou};
use crate::{Dossier, journal};

/// Ce que le nom d'un rangement gagne pendant qu'il s'efface.
pub const EN_COURS: &str = ".effacement";

/// Le dossier d'un rangement où vont les restes venus d'ailleurs.
const AILLEURS: &str = "ailleurs";

/// Un rangement encore sur le disque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conserve {
    /// Le nom de son dossier dans `sauvegardes\` : c'est lui que reçoit [`effacer`].
    pub nom: String,
    /// Son chemin complet.
    pub dossier: String,
    /// Quand il a été fait, en secondes depuis 1970.
    pub quand: i64,
    /// La place qu'il prend, en octets.
    pub taille: u64,
    /// Ce qu'il contient, par son nom dans le dossier, sans les notes du socle.
    pub contenu: Vec<Reste>,
    /// Les processus qui tournent depuis ce dossier (leur exe) : à fermer avant d'effacer.
    pub en_cours: Vec<String>,
}

/// La date d'un rangement, lue dans son nom : `ancienne-version-<secondes>`, avec un numéro s'il y en a eu deux dans la
/// même seconde, et [`EN_COURS`] si son effacement s'est arrêté en route. Rien pour tout autre nom.
fn date_du_nom(nom: &str) -> Option<i64> {
    let reste = nom.strip_prefix(PREFIXE)?;
    let reste = reste.strip_suffix(EN_COURS).unwrap_or(reste);
    let (date, numero) = match reste.split_once('-') {
        Some((date, numero)) => (date, Some(numero)),
        None => (reste, None),
    };
    let chiffres = |texte: &str| !texte.is_empty() && texte.bytes().all(|o| o.is_ascii_digit());
    if !chiffres(date) || !numero.is_none_or(chiffres) {
        return None;
    }
    date.parse().ok()
}

/// Le dossier d'un rangement, s'il en est un : son nom exact, et un vrai dossier, pas un lien ni une jonction.
fn chemin_du_rangement(dossier: &Dossier, nom: &str) -> Option<PathBuf> {
    date_du_nom(nom)?;
    let chemin = dossier.sauvegardes().join(nom);
    let infos = fs::symlink_metadata(&chemin).ok()?;
    (infos.is_dir() && !infos.is_symlink()).then_some(chemin)
}

/// Une entrée directe d'un rangement, par son nom.
fn en_reste(chemin: &Path, nom: String) -> Reste {
    let est_dossier = fs::symlink_metadata(chemin).is_ok_and(|infos| infos.is_dir());
    Reste {
        genre: if est_dossier {
            Genre::Dossier
        } else {
            Genre::Fichier
        },
        chemin: nom,
        detail: String::new(),
        taille: taille(chemin),
    }
}

/// Ce que contient un rangement, trié par nom ; ce qui venait d'ailleurs se montre un à un.
fn contenu(rangement: &Path) -> Vec<Reste> {
    let lire = |lieu: &Path| -> Vec<(PathBuf, String)> {
        fs::read_dir(lieu)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| (e.path(), e.file_name().to_string_lossy().into_owned()))
            .collect()
    };
    let mut liste = Vec::new();
    for (chemin, nom) in lire(rangement) {
        if nom == NOTE || nom == NOTE_DEMARRAGE {
            continue;
        }
        if nom == AILLEURS && !chemin.is_symlink() && chemin.is_dir() {
            liste.extend(
                lire(&chemin)
                    .into_iter()
                    .map(|(sous, sous_nom)| en_reste(&sous, format!("{AILLEURS}\\{sous_nom}"))),
            );
        } else {
            liste.push(en_reste(&chemin, nom));
        }
    }
    liste.sort_by(|a, b| a.chemin.cmp(&b.chemin));
    liste
}

/// Les rangements encore sur le disque, le plus récent d'abord. Aucun pour une appli élevée en permanence : elle
/// n'efface rien dans un dossier que tout programme du compte peut modifier, l'utilisateur le fait à la main.
pub fn conserves(dossier: &Dossier) -> Vec<Conserve> {
    conserves_avec(dossier, &systeme::processus())
}

fn conserves_avec(dossier: &Dossier, processus: &[PathBuf]) -> Vec<Conserve> {
    if dossier.reserve().is_some() {
        return Vec::new();
    }
    let mut liste: Vec<Conserve> = fs::read_dir(dossier.sauvegardes())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entree| {
            let nom = entree.file_name().into_string().ok()?;
            let chemin = chemin_du_rangement(dossier, &nom)?;
            Some(Conserve {
                quand: date_du_nom(&nom)?,
                dossier: chemin.display().to_string(),
                taille: taille(&chemin),
                contenu: contenu(&chemin),
                en_cours: lances_depuis(std::slice::from_ref(&chemin), processus),
                nom,
            })
        })
        .collect();
    liste.sort_by(|a, b| b.quand.cmp(&a.quand).then_with(|| b.nom.cmp(&a.nom)));
    liste
}

/// Efface pour de bon le rangement `nom` ([`Conserve::nom`]), à la demande de l'utilisateur, et rend la place libérée,
/// en octets. Les liens qu'il contient partent, jamais ce qu'ils désignent.
///
/// # Errors
/// Rien n'est effacé si l'appli est élevée en permanence, si `nom` n'est pas un rangement du socle, si un processus vu
/// par Windows tourne depuis ce dossier ou si un de ses fichiers est ouvert. Un effacement qui s'arrête en route dit où
/// est le reste, qui se reprend sous `nom` suivi de [`EN_COURS`].
pub fn effacer(dossier: &Dossier, nom: &str) -> Result<u64, String> {
    effacer_avec(dossier, nom, &systeme::processus())
}

fn effacer_avec(dossier: &Dossier, nom: &str, processus: &[PathBuf]) -> Result<u64, String> {
    let _verrou = verrou();
    if dossier.reserve().is_some() {
        return Err(
            "cette appli tourne en administrateur : efface ce dossier toi-même, dans les sauvegardes"
                .to_owned(),
        );
    }
    let chemin = chemin_du_rangement(dossier, nom)
        .ok_or_else(|| "ce n'est pas un rangement de l'ancienne version, ou il n'est plus là".to_owned())?;
    let en_cours = lances_depuis(std::slice::from_ref(&chemin), processus);
    if !en_cours.is_empty() {
        return Err(format!(
            "l'ancienne version tourne encore ({}) : ferme-la d'abord",
            en_cours.join(", ")
        ));
    }
    let place = taille(&chemin);
    let a_effacer = if nom.ends_with(EN_COURS) {
        chemin
    } else {
        let renomme = dossier.sauvegardes().join(format!("{nom}{EN_COURS}"));
        fs::rename(&chemin, &renomme).map_err(|e| {
            format!("rien n'a été effacé, un de ses fichiers est sans doute ouvert ailleurs : {e}")
        })?;
        renomme
    };
    if let Err(e) = fs::remove_dir_all(&a_effacer) {
        let suite = format!(
            "effacement incomplet, il en reste dans {} : {e}",
            a_effacer.display()
        );
        journal::consigner(dossier, "ancienne version", &suite);
        return Err(suite);
    }
    journal::consigner(
        dossier,
        "ancienne version",
        &format!("rangement {nom} effacé pour de bon, à la demande de l'utilisateur ({place} octets)"),
    );
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOM: &str = "ancienne-version-1766800000";

    /// Un dossier de données avec un rangement, et une autre sauvegarde qui ne doit jamais bouger.
    fn avec_un_rangement() -> (tempfile::TempDir, Dossier, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let range = dossier.sauvegardes().join(NOM);
        fs::create_dir_all(range.join("programme").join("dedans")).unwrap();
        fs::write(
            range.join("programme").join("dedans").join("vieux.exe"),
            b"ancien exe",
        )
        .unwrap();
        fs::write(range.join("config.json"), "{}").unwrap();
        fs::create_dir_all(range.join("ailleurs").join("1-AriaEssai")).unwrap();
        fs::write(range.join("ailleurs").join("1-AriaEssai").join("a"), "abc").unwrap();
        fs::write(range.join(NOTE), "{}").unwrap();
        fs::write(range.join(NOTE_DEMARRAGE), "[]").unwrap();
        fs::write(dossier.sauvegardes().join("autre.json"), "à garder").unwrap();
        (temp, dossier, range)
    }

    fn jonction(lien: &Path, cible: &Path) {
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(lien)
            .arg(cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
    }

    #[test]
    fn seul_le_nom_exact_d_un_rangement_est_reconnu() {
        assert_eq!(date_du_nom("ancienne-version-1766800000"), Some(1_766_800_000));
        assert_eq!(date_du_nom("ancienne-version-1766800000-2"), Some(1_766_800_000));
        assert_eq!(
            date_du_nom("ancienne-version-1766800000-2.effacement"),
            Some(1_766_800_000)
        );
        for refuse in [
            "",
            "versions",
            "ancienne-version-",
            "ancienne-version-abc",
            "ancienne-version-12-",
            "ancienne-version-12-2-3",
            "ancienne-version-+12",
            "ancienne-version-12.",
            "ancienne-version-12 ",
            "ancienne-version-12\\..\\..",
            "ancienne-version-12/..",
            "..\\ancienne-version-12",
            "ancienne-version-99999999999999999999",
            "ancienne-version-12.effacement.effacement",
        ] {
            assert_eq!(date_du_nom(refuse), None, "{refuse}");
        }
    }

    #[test]
    fn un_rangement_se_montre_avec_sa_place_et_son_contenu() {
        let (_temp, dossier, range) = avec_un_rangement();
        // Un dossier au bon début, mais pas au bon nom ; un fichier au bon nom : ni l'un ni l'autre.
        fs::create_dir_all(dossier.sauvegardes().join("ancienne-version-a-moi")).unwrap();
        fs::write(dossier.sauvegardes().join("ancienne-version-12"), "").unwrap();
        let liste = conserves_avec(
            &dossier,
            &[range.join("programme").join("dedans").join("vieux.exe")],
        );
        assert_eq!(liste.len(), 1, "{liste:?}");
        let vu = &liste[0];
        assert_eq!((vu.nom.as_str(), vu.quand, vu.taille), (NOM, 1_766_800_000, 19));
        assert_eq!(vu.en_cours.len(), 1);
        let contenu: Vec<(&str, u64)> = vu.contenu.iter().map(|r| (r.chemin.as_str(), r.taille)).collect();
        assert_eq!(
            contenu,
            vec![
                ("ailleurs\\1-AriaEssai", 3),
                ("config.json", 2),
                ("programme", 10)
            ]
        );
    }

    #[test]
    fn effacer_rend_la_place_et_ne_touche_a_rien_d_autre() {
        let (_temp, dossier, range) = avec_un_rangement();
        // Un fichier en lecture seule, comme en laissent certains programmes.
        let protege = range.join("config.json");
        let mut droits = fs::metadata(&protege).unwrap().permissions();
        droits.set_readonly(true);
        fs::set_permissions(&protege, droits).unwrap();
        assert_eq!(effacer_avec(&dossier, NOM, &[]).unwrap(), 19);
        assert!(conserves_avec(&dossier, &[]).is_empty());
        assert!(!range.exists());
        assert!(!dossier.sauvegardes().join(format!("{NOM}{EN_COURS}")).exists());
        assert!(dossier.sauvegardes().join("autre.json").is_file());
        assert!(
            journal::lire(&dossier)
                .iter()
                .any(|o| o.genre == "ancienne version" && o.bilan.contains("effacé pour de bon"))
        );
        assert!(effacer_avec(&dossier, NOM, &[]).is_err(), "il n'est plus là");
    }

    #[test]
    fn un_nom_qui_n_est_pas_un_rangement_n_efface_rien() {
        let (temp, dossier, range) = avec_un_rangement();
        let voisin = temp.path().join("ancienne-version-12");
        fs::create_dir_all(&voisin).unwrap();
        for nom in [
            "",
            ".",
            "..",
            "autre.json",
            "..\\..\\ancienne-version-12",
            "../../ancienne-version-12",
            &voisin.display().to_string(),
        ] {
            assert!(effacer_avec(&dossier, nom, &[]).is_err(), "{nom}");
        }
        assert!(voisin.is_dir() && range.is_dir());
        assert!(dossier.sauvegardes().join("autre.json").is_file());
    }

    #[test]
    fn un_lien_ne_mene_l_effacement_nulle_part() {
        let (temp, dossier, range) = avec_un_rangement();
        let precieux = temp.path().join("precieux");
        fs::create_dir_all(&precieux).unwrap();
        fs::write(precieux.join("a.txt"), "a").unwrap();
        // Un lien au nom d'un rangement : ni montré, ni effacé.
        let faux = dossier.sauvegardes().join("ancienne-version-12");
        jonction(&faux, &precieux);
        assert_eq!(conserves_avec(&dossier, &[]).len(), 1);
        assert!(effacer_avec(&dossier, "ancienne-version-12", &[]).is_err());
        // Un lien dans le rangement : il part, pas ce qu'il désigne.
        jonction(&range.join("lien"), &precieux);
        effacer_avec(&dossier, NOM, &[]).unwrap();
        assert!(!range.exists());
        assert!(precieux.join("a.txt").is_file());
        fs::remove_dir(&faux).unwrap();
    }

    #[test]
    fn rien_ne_s_efface_tant_que_l_ancienne_version_tourne() {
        let (_temp, dossier, range) = avec_un_rangement();
        let exe = range.join("programme").join("dedans").join("vieux.exe");
        let refus = effacer_avec(&dossier, NOM, &[exe]).unwrap_err();
        assert!(refus.contains("tourne encore"), "{refus}");
        assert!(range.join("config.json").is_file());
    }

    /// Un fichier ouvert arrête tout avant la première suppression : le rangement reste entier, sous son nom.
    #[cfg(windows)]
    #[test]
    fn un_fichier_ouvert_garde_le_rangement_entier() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_temp, dossier, range) = avec_un_rangement();
        let exe = range.join("programme").join("dedans").join("vieux.exe");
        let ouvert = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&exe)
            .unwrap();
        let refus = effacer_avec(&dossier, NOM, &[]).unwrap_err();
        assert!(refus.contains("rien n'a été effacé"), "{refus}");
        assert!(range.join("config.json").is_file() && exe.is_file());
        drop(ouvert);
        effacer_avec(&dossier, NOM, &[]).unwrap();
        assert!(!range.exists());
    }

    /// [`effacer_avec`], redemandé tant que `passager` reconnaît le refus : un antivirus tient parfois quelques instants
    /// un exe qui vient de se lancer ou de s'arrêter.
    #[cfg(windows)]
    fn effacer_en_insistant(dossier: &Dossier, nom: &str, passager: &str) -> Result<u64, String> {
        for _ in 0..50 {
            match effacer_avec(dossier, nom, &[]) {
                Err(refus) if refus.contains(passager) => {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                resultat => return resultat,
            }
        }
        effacer_avec(dossier, nom, &[])
    }

    /// Un exe lancé que la liste des processus n'a pas donné : Windows laisse renommer, puis refuse de l'effacer. Le reste
    /// se montre sous son nouveau nom, et se reprend une fois l'exe arrêté.
    #[cfg(windows)]
    #[test]
    fn un_exe_lance_mais_pas_vu_arrete_l_effacement_qui_se_reprend() {
        let (_temp, dossier, range) = avec_un_rangement();
        let exe = range.join("programme").join("dedans").join("vieux.exe");
        let systeme = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        fs::copy(systeme.join("PING.EXE"), &exe).unwrap();
        let mut lance = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .current_dir(&systeme)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let refus = effacer_en_insistant(&dossier, NOM, "rien n'a été effacé");
        let restes = conserves_avec(&dossier, &[]);
        lance.kill().unwrap();
        lance.wait().unwrap();
        assert!(refus.unwrap_err().contains("effacement incomplet"));
        let nom = format!("{NOM}{EN_COURS}");
        assert_eq!(restes.len(), 1, "{restes:?}");
        assert_eq!(restes[0].nom, nom);
        effacer_en_insistant(&dossier, &nom, "effacement incomplet").unwrap();
        assert!(conserves_avec(&dossier, &[]).is_empty());
        assert!(dossier.sauvegardes().join("autre.json").is_file());
    }

    #[test]
    fn un_effacement_interrompu_se_montre_et_se_reprend() {
        let (_temp, dossier, range) = avec_un_rangement();
        let nom = format!("{NOM}{EN_COURS}");
        fs::rename(&range, dossier.sauvegardes().join(&nom)).unwrap();
        assert_eq!(conserves_avec(&dossier, &[])[0].nom, nom);
        effacer_avec(&dossier, &nom, &[]).unwrap();
        assert!(conserves_avec(&dossier, &[]).is_empty());
    }

    #[test]
    fn une_appli_elevee_n_efface_rien() {
        let (temp, dossier, range) = avec_un_rangement();
        let elevee = dossier.avec_programme_reserve(temp.path().join("programmes"));
        assert!(conserves_avec(&elevee, &[]).is_empty());
        assert!(effacer_avec(&elevee, NOM, &[]).is_err());
        assert!(range.is_dir());
    }
}

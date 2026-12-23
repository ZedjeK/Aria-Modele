//! Module « Droits administrateur » (docs/CONTRAT.md, « Modules en option », « Réseau et droits ») : ce qui ne
//! demande pas la fenêtre.
//!
//! L'appli tourne avec les droits de l'utilisateur. Une opération qui exige les droits administrateur est déclarée
//! dans son code, par un nom ; elle est lancée seule, par une copie élevée de l'exe (accord de Windows, UAC), qui
//! fait cette opération et rien d'autre, puis s'arrête.
//!
//! - **Demande et réponse** passent par deux fichiers JSON de `cache\eleve\`. La copie élevée les traite comme des
//!   entrées non fiables : elle vérifie leur emplacement et ne lit que la demande.
//! - **L'exe** est celui de l'appli en cours ; son empreinte, prise au lancement, est vérifiée juste avant
//!   l'élévation : un exe remplacé entre-temps n'est jamais élevé.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

/// L'argument de la copie élevée, suivi du nom de l'opération et des chemins de la demande et de la réponse.
pub const ARGUMENT_OPERATION: &str = "--operation-elevee";

/// Le dossier des demandes et des réponses, dans `cache\`.
pub const DOSSIER_ELEVE: &str = "eleve";

/// Un nom d'opération acceptable : 1 à 48 minuscules, chiffres ou tirets.
pub fn nom_valide(nom: &str) -> bool {
    (1..=48).contains(&nom.len())
        && nom
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Une bibliothèque que l'appli livre à côté de son exe et charge elle-même (décision 0020), comme celle d'un
/// pilote. Réservée à une appli élevée en permanence : son programme est dans un dossier que seuls les
/// administrateurs modifient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DllLivree {
    /// Le nom du fichier tel que livré, sans dossier (`wireguard.dll`).
    pub nom: &'static str,
    /// Son SHA-256, en 64 caractères hexadécimaux.
    pub sha256: &'static str,
}

/// Les bibliothèques déclarées par l'appli, gardées pour la garde d'élévation et pour le chargement.
static LIVREES: OnceLock<&'static [DllLivree]> = OnceLock::new();

/// Au lancement, avant tout : retient les bibliothèques déclarées (la copie et le processus élevés aussi).
pub(crate) fn retenir_dll(declarees: &'static [DllLivree]) {
    let _ = LIVREES.set(declarees);
}

pub(crate) fn dll_livrees() -> &'static [DllLivree] {
    LIVREES.get().copied().unwrap_or_default()
}

/// Des déclarations utilisables : un nom de fichier simple en `.dll`, une empreinte de 64 caractères hexadécimaux,
/// aucun nom deux fois.
///
/// # Errors
/// La première déclaration qui ne convient pas, avec la raison.
pub fn verifier_declarations(declarees: &[DllLivree]) -> Result<(), String> {
    for (rang, dll) in declarees.iter().enumerate() {
        let simple = !dll.nom.contains(['\\', '/', ':'])
            && Path::new(dll.nom)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"));
        if !simple {
            return Err(format!(
                "bibliothèque livrée « {} » : un nom de fichier en .dll, sans dossier",
                dll.nom
            ));
        }
        if dll.sha256.len() != 64 || !dll.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!(
                "bibliothèque livrée « {} » : son empreinte SHA-256 doit faire 64 caractères hexadécimaux",
                dll.nom
            ));
        }
        let deja = declarees
            .iter()
            .take(rang)
            .any(|d| d.nom.eq_ignore_ascii_case(dll.nom));
        if deja {
            return Err(format!("bibliothèque livrée « {} » déclarée deux fois", dll.nom));
        }
    }
    Ok(())
}

fn empreinte_de(fichier: &mut File) -> io::Result<[u8; 32]> {
    let mut calcul = Sha256::new();
    let mut tampon = vec![0_u8; 64 * 1024];
    loop {
        let lus = fichier.read(&mut tampon)?;
        let Some(morceau) = tampon.get(..lus).filter(|m| !m.is_empty()) else {
            break;
        };
        calcul.update(morceau);
    }
    Ok(calcul.finalize().into())
}

/// Le SHA-256 d'un fichier ; rien s'il ne se lit pas.
pub(crate) fn empreinte(chemin: &Path) -> Option<[u8; 32]> {
    empreinte_de(&mut File::open(chemin).ok()?).ok()
}

fn egale(empreinte: &[u8; 32], attendue: &str) -> bool {
    let lue: String = empreinte.iter().map(|o| format!("{o:02x}")).collect();
    lue.eq_ignore_ascii_case(attendue)
}

/// Pourquoi les `.dll` de `dossier` interdisent d'élever l'exe qui s'y trouve : Windows pourrait les charger dans la
/// copie élevée. Rien à dire si chacun est déclaré et a l'empreinte attendue.
pub fn dll_refusee(dossier: &Path, declarees: &[DllLivree]) -> Option<String> {
    let entrees = match std::fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(e) => {
            return Some(format!(
                "le dossier de l'exe ne se lit pas ({e}) : aucune élévation"
            ));
        }
    };
    for entree in entrees {
        let Ok(entree) = entree else {
            return Some("le dossier de l'exe ne se lit pas en entier : aucune élévation".to_owned());
        };
        let chemin = entree.path();
        if !chemin.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll")) {
            continue;
        }
        let nom = entree.file_name().to_string_lossy().into_owned();
        let Some(dll) = declarees.iter().find(|d| d.nom.eq_ignore_ascii_case(&nom)) else {
            return Some(format!(
                "un fichier {nom} est posé à côté de l'exe : aucune élévation tant qu'il est là"
            ));
        };
        if !empreinte(&chemin).is_some_and(|e| egale(&e, dll.sha256)) {
            return Some(format!(
                "{nom} n'a pas l'empreinte de la bibliothèque livrée avec l'appli : aucune élévation. Réinstalle \
                 l'appli depuis le zip d'une version."
            ));
        }
    }
    None
}

/// Charge une bibliothèque livrée et déclarée, depuis le programme installé, après avoir vérifié son empreinte ; ses
/// dépendances viennent de System32. Rend son module (`HMODULE`), à passer à `GetProcAddress`. Jamais déchargée.
///
/// # Errors
/// Un nom non déclaré, un exe hors du dossier réservé, des droits qui ne réservent pas le dossier, une empreinte qui
/// diffère, ou Windows qui refuse de charger.
#[cfg(windows)]
pub fn charger_dll_livree(nom: &str) -> Result<*mut std::ffi::c_void, String> {
    let exe = std::env::current_exe().map_err(|e| format!("exe introuvable : {e}"))?;
    let dossier = exe
        .parent()
        .ok_or_else(|| "dossier de l'exe introuvable".to_owned())?;
    let nom = declaree(nom, dll_livrees())?.nom;
    // En développement, une appli élevée tourne depuis son dossier de compilation (décision 0017).
    if !cfg!(debug_assertions) {
        let attendu = crate::reserve::windows::programmes()
            .map_err(|e| format!("le dossier des programmes de Windows est introuvable : {e}"))?
            .join(crate::identite::nom_exe());
        if !crate::installation::meme_dossier(dossier, &attendu) {
            return Err(format!(
                "« {nom} » ne se charge que depuis l'appli installée dans « {} »",
                attendu.display()
            ));
        }
        for chemin in [dossier.to_path_buf(), dossier.join(nom)] {
            match crate::reserve::windows::pourquoi_non_reserve(&chemin) {
                Ok(None) => {}
                Ok(Some(raison)) => return Err(raison),
                Err(e) => return Err(format!("« {} » : droits illisibles ({e})", chemin.display())),
            }
        }
    }
    charger(dossier, nom, dll_livrees())
}

#[cfg(windows)]
fn declaree<'a>(nom: &str, declarees: &'a [DllLivree]) -> Result<&'a DllLivree, String> {
    declarees
        .iter()
        .find(|d| d.nom.eq_ignore_ascii_case(nom))
        .ok_or_else(|| format!("« {nom} » n'est pas une bibliothèque déclarée par l'appli"))
}

#[cfg(windows)]
fn charger(dossier: &Path, nom: &str, declarees: &[DllLivree]) -> Result<*mut std::ffi::c_void, String> {
    use std::os::windows::fs::OpenOptionsExt;

    /// `FILE_SHARE_READ` : d'autres peuvent lire le fichier, personne ne l'écrit ni ne le remplace.
    const LECTURE_SEULE: u32 = 1;

    let dll = declaree(nom, declarees)?;
    let chemin = dossier.join(dll.nom);
    // Tenu ouvert jusqu'au chargement : le fichier contrôlé est celui qui se charge.
    let mut fichier = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(LECTURE_SEULE)
        .open(&chemin)
        .map_err(|e| format!("« {} » ne s'ouvre pas : {e}", chemin.display()))?;
    let lue =
        empreinte_de(&mut fichier).map_err(|e| format!("« {} » ne se lit pas : {e}", chemin.display()))?;
    if !egale(&lue, dll.sha256) {
        return Err(format!(
            "{} n'a pas l'empreinte de la bibliothèque livrée avec l'appli",
            dll.nom
        ));
    }
    let module = crate::reserve::windows::charger_bibliotheque(&chemin)
        .map_err(|e| format!("Windows n'a pas chargé {} : {e}", dll.nom));
    drop(fichier);
    module
}

/// Ce que la copie élevée reçoit en arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancement {
    pub operation: String,
    pub demande: PathBuf,
    pub reponse: PathBuf,
}

/// Les paramètres de la copie élevée, entre guillemets : un chemin du profil peut contenir des espaces, jamais de
/// guillemet (Windows les refuse dans un nom).
///
/// # Errors
/// Un nom d'opération refusé, ou un chemin qui contient un guillemet.
pub fn parametres(lancement: &Lancement) -> Result<String, String> {
    if !nom_valide(&lancement.operation) {
        return Err(format!("nom d'opération refusé : « {} »", lancement.operation));
    }
    let mut texte = format!("{ARGUMENT_OPERATION} {}", lancement.operation);
    for chemin in [&lancement.demande, &lancement.reponse] {
        let chemin = chemin.display().to_string();
        if chemin.contains('"') {
            return Err(format!("chemin refusé : {chemin}"));
        }
        texte.push_str(&format!(" \"{chemin}\""));
    }
    Ok(texte)
}

/// Lit les arguments de la copie élevée, s'il y en a. Les chemins doivent être des fichiers `.json` de
/// `.Aria-<Nom>\cache\eleve\` : rien d'autre n'est lu ni écrit.
pub fn lancement<I, S>(arguments: I, dossier_donnees: &str) -> Option<Result<Lancement, String>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let arguments: Vec<String> = arguments.into_iter().map(|a| a.as_ref().to_owned()).collect();
    let position = arguments.iter().position(|a| a == ARGUMENT_OPERATION)?;
    let suite = &arguments[position + 1..];
    let [operation, demande, reponse, ..] = suite else {
        return Some(Err("arguments incomplets".to_owned()));
    };
    if !nom_valide(operation) {
        return Some(Err(format!("nom d'opération refusé : « {operation} »")));
    }
    let (demande, reponse) = (PathBuf::from(demande), PathBuf::from(reponse));
    for chemin in [&demande, &reponse] {
        if !place_acceptee(chemin, dossier_donnees) {
            return Some(Err(format!("emplacement refusé : {}", chemin.display())));
        }
    }
    Some(Ok(Lancement {
        operation: operation.clone(),
        demande,
        reponse,
    }))
}

/// Le chemin est-il un `.json` directement dans `<…>\.Aria-<Nom>\cache\eleve\`, sans `..` ?
fn place_acceptee(chemin: &Path, dossier_donnees: &str) -> bool {
    use std::path::Component;
    if !chemin.is_absolute()
        || chemin
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return false;
    }
    let noms: Vec<String> = chemin
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let [.., donnees, cache, eleve, fichier] = noms.as_slice() else {
        return false;
    };
    donnees.eq_ignore_ascii_case(dossier_donnees)
        && cache.eq_ignore_ascii_case(crate::donnees::DOSSIER_CACHE)
        && eleve.eq_ignore_ascii_case(DOSSIER_ELEVE)
        && Path::new(fichier)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Lancement {
        let base = if cfg!(windows) {
            PathBuf::from(r"C:\Users\Jean Dupont\.Aria-Atlas\cache\eleve")
        } else {
            PathBuf::from("/home/jean dupont/.Aria-Atlas/cache/eleve")
        };
        Lancement {
            operation: "regler-pare-feu".to_owned(),
            demande: base.join("1-demande.json"),
            reponse: base.join("1-reponse.json"),
        }
    }

    #[test]
    fn aller_retour_des_arguments() {
        let attendu = exemple();
        let texte = parametres(&attendu).unwrap();
        assert!(
            texte.starts_with("--operation-elevee regler-pare-feu \""),
            "{texte}"
        );
        // Ce que Windows donnerait à la copie : les guillemets retirés.
        let arguments = [
            "--operation-elevee".to_owned(),
            attendu.operation.clone(),
            attendu.demande.display().to_string(),
            attendu.reponse.display().to_string(),
        ];
        assert_eq!(lancement(&arguments, ".Aria-Atlas"), Some(Ok(attendu)));
        assert_eq!(lancement(["--silencieux"], ".Aria-Atlas"), None);
    }

    #[test]
    fn emplacements_refuses() {
        let bon = exemple();
        let mut ailleurs = bon.clone();
        ailleurs.demande = PathBuf::from(if cfg!(windows) {
            r"C:\Windows\x.json"
        } else {
            "/etc/x.json"
        });
        let mut remonte = bon.clone();
        remonte.reponse = bon.reponse.parent().unwrap().join("..").join("x.json");
        let mut autre_appli = bon.clone();
        autre_appli.demande = PathBuf::from(
            bon.demande
                .display()
                .to_string()
                .replace(".Aria-Atlas", ".Aria-Autre"),
        );
        let mut pas_json = bon.clone();
        pas_json.demande.set_extension("exe");
        for refuse in [ailleurs, remonte, autre_appli, pas_json] {
            let arguments = [
                "--operation-elevee".to_owned(),
                refuse.operation.clone(),
                refuse.demande.display().to_string(),
                refuse.reponse.display().to_string(),
            ];
            assert!(
                matches!(lancement(&arguments, ".Aria-Atlas"), Some(Err(_))),
                "{refuse:?}"
            );
        }
        assert!(matches!(
            lancement(["--operation-elevee", "x"], ".Aria-Atlas"),
            Some(Err(_))
        ));
    }

    /// Le SHA-256 de « abc ».
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    const LIVREE: &[DllLivree] = &[DllLivree {
        nom: "wireguard.dll",
        sha256: ABC,
    }];

    #[test]
    fn seule_la_dll_declaree_et_intacte_laisse_elever() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(dll_refusee(temp.path(), &[]), None);
        // La casse du nom ne compte pas, comme pour Windows.
        std::fs::write(temp.path().join("WireGuard.DLL"), "abc").unwrap();
        assert_eq!(dll_refusee(temp.path(), LIVREE), None);
        assert!(dll_refusee(temp.path(), &[]).is_some_and(|r| r.contains("WireGuard.DLL")));
        // Une seconde bibliothèque, non déclarée, suffit à refuser.
        std::fs::write(temp.path().join("version.dll"), "x").unwrap();
        assert!(dll_refusee(temp.path(), LIVREE).is_some_and(|r| r.contains("version.dll")));
    }

    #[test]
    fn une_dll_declaree_mais_changee_bloque() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("wireguard.dll"), "abd").unwrap();
        assert!(dll_refusee(temp.path(), LIVREE).is_some_and(|r| r.contains("empreinte")));
    }

    #[test]
    fn un_dossier_illisible_bloque() {
        let temp = tempfile::tempdir().unwrap();
        assert!(dll_refusee(&temp.path().join("absent"), LIVREE).is_some());
    }

    #[test]
    fn des_declarations_mal_formees_sont_refusees() {
        assert_eq!(verifier_declarations(LIVREE), Ok(()));
        for (nom, sha256) in [
            (r"sous\a.dll", ABC),
            ("sous/a.dll", ABC),
            (r"..\a.dll", ABC),
            ("C:a.dll", ABC),
            ("a.exe", ABC),
            ("", ABC),
            ("a.dll", "abc"),
            (
                "a.dll",
                "zz7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
        ] {
            let une = [DllLivree { nom, sha256 }];
            assert!(verifier_declarations(&une).is_err(), "{nom} {sha256}");
        }
        let deux = [
            DllLivree {
                nom: "a.dll",
                sha256: ABC,
            },
            DllLivree {
                nom: "A.DLL",
                sha256: ABC,
            },
        ];
        assert!(verifier_declarations(&deux).is_err());
    }

    /// Une vraie bibliothèque de Windows, copiée sous un autre nom, se charge par la voie du socle.
    #[cfg(windows)]
    #[test]
    fn une_dll_declaree_se_charge_et_une_autre_non() {
        let temp = tempfile::tempdir().unwrap();
        let systeme = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
        let copie = temp.path().join("essai.dll");
        std::fs::copy(systeme.join("version.dll"), &copie).unwrap();
        let empreinte: String = empreinte(&copie)
            .unwrap()
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        let bonne = [DllLivree {
            nom: "essai.dll",
            sha256: Box::leak(empreinte.into_boxed_str()),
        }];
        let module = charger(temp.path(), "essai.dll", &bonne).unwrap();
        assert!(!module.is_null());
        let fausse = [DllLivree {
            nom: "essai.dll",
            sha256: ABC,
        }];
        assert!(
            charger(temp.path(), "essai.dll", &fausse)
                .unwrap_err()
                .contains("empreinte")
        );
        assert!(
            charger(temp.path(), "autre.dll", &bonne)
                .unwrap_err()
                .contains("déclarée")
        );
        // Encore chargée, elle empêcherait d'effacer le dossier de l'essai.
        // SAFETY : la poignée vient de `charger`, et rien de cette bibliothèque ne sert après.
        #[allow(unsafe_code)]
        let rendue =
            unsafe { windows::Win32::Foundation::FreeLibrary(windows::Win32::Foundation::HMODULE(module)) };
        rendue.unwrap();
        temp.close().unwrap();
    }

    #[test]
    fn noms_d_operation() {
        assert!(nom_valide("regler-pare-feu"));
        for mauvais in ["", "Regler", "a b", "x;y", &"a".repeat(49)] {
            assert!(!nom_valide(mauvais), "{mauvais}");
        }
        let mut lancement = exemple();
        lancement.operation = "a&b".to_owned();
        assert!(parametres(&lancement).is_err());
    }
}

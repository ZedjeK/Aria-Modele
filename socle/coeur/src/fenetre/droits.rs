//! Module « Droits administrateur », côté fenêtre (fonction `droits`).
//!
//! L'appli déclare ses opérations élevées (`Appli::operations_elevees`) : un nom et une fonction qui reçoit la
//! demande en JSON et rend la réponse en JSON. [`executer_eleve`] la lance seule, avec l'accord de Windows (UAC),
//! dans une copie élevée de l'exe qui fait cette opération, écrit sa réponse et s'arrête, sans fenêtre.
//!
//! ```ignore
//! fn regler_pare_feu(demande: &serde_json::Value) -> Result<serde_json::Value, String> { … }
//!
//! Appli::new(…).operations_elevees(&[("regler-pare-feu", regler_pare_feu)])
//!
//! // Dans une commande async de l'appli :
//! let reponse = droits::executer_eleve(&app, "regler-pare-feu", &json!({ "port": 8420 }))?;
//! ```
//!
//! Garde-fous : seul un nom déclaré se lance ; l'exe élevé est celui en cours, et son empreinte prise au lancement
//! est vérifiée juste avant ; aucune élévation si un `.dll` est posé à côté de l'exe (Windows le chargerait dans la
//! copie élevée) ; la copie élevée ne lit que sa demande, à un emplacement vérifié, et n'ouvre ni fenêtre ni Tauri.

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use super::Etat;
use crate::droits::{DOSSIER_ELEVE, Lancement, nom_valide, parametres};
use crate::{donnees, journal};

/// Une opération élevée : la demande en JSON, la réponse en JSON ou un message d'erreur.
pub type Operation = fn(&Value) -> Result<Value, String>;

/// Les opérations déclarées par l'appli, gardées pour la fenêtre et pour la copie élevée.
static OPERATIONS: OnceLock<&'static [(&'static str, Operation)]> = OnceLock::new();

/// L'empreinte de l'exe au lancement.
static EMPREINTE: OnceLock<Option<[u8; 32]>> = OnceLock::new();

/// La taille au plus d'une demande ou d'une réponse.
const TAILLE_MAX: u64 = 1024 * 1024;

/// Le temps laissé à l'opération, une fois l'accord donné.
const ATTENTE: Duration = Duration::from_secs(300);

fn empreinte(chemin: &Path) -> Option<[u8; 32]> {
    use std::io::Read;
    let mut fichier = std::fs::File::open(chemin).ok()?;
    let mut calcul = Sha256::new();
    let mut tampon = vec![0_u8; 64 * 1024];
    loop {
        let lus = fichier.read(&mut tampon).ok()?;
        if lus == 0 {
            break;
        }
        calcul.update(tampon.get(..lus)?);
    }
    Some(calcul.finalize().into())
}

/// Au lancement, avant tout : retient les opérations déclarées (la copie élevée en a besoin aussi).
pub fn retenir(operations: &'static [(&'static str, Operation)]) {
    let _ = OPERATIONS.set(operations);
}

/// Au lancement de l'appli (pas de la copie élevée) : l'empreinte de l'exe, comparée avant chaque élévation.
pub fn prendre_empreinte() {
    EMPREINTE.get_or_init(|| std::env::current_exe().ok().and_then(|exe| empreinte(&exe)));
}

fn trouver(nom: &str) -> Option<Operation> {
    OPERATIONS
        .get()?
        .iter()
        .find(|(n, _)| *n == nom && nom_valide(n))
        .map(|(_, f)| *f)
}

/// La copie élevée, lancée avec `--operation-elevee` : lit la demande, fait l'opération, écrit la réponse.
/// Code de sortie : 0 si la réponse est écrite (succès ou erreur de l'opération dedans), 2 sinon.
pub fn executer_dans_la_copie(lancement: Result<Lancement, String>) -> i32 {
    let Ok(lancement) = lancement else {
        return 2;
    };
    let reponse = match lire_demande(&lancement.demande) {
        Err(e) => serde_json::json!({ "erreur": e }),
        Ok(demande) => match trouver(&lancement.operation) {
            None => {
                serde_json::json!({ "erreur": format!("opération inconnue : « {} »", lancement.operation) })
            }
            Some(operation) => match operation(&demande) {
                Ok(valeur) => serde_json::json!({ "ok": valeur }),
                Err(e) => serde_json::json!({ "erreur": e }),
            },
        },
    };
    let ecrite = serde_json::to_vec(&reponse)
        .ok()
        .is_some_and(|octets| donnees::ecrire_entier(&lancement.reponse, &octets).is_ok());
    if ecrite { 0 } else { 2 }
}

fn lire_demande(chemin: &Path) -> Result<Value, String> {
    let taille = std::fs::metadata(chemin)
        .map_err(|e| format!("demande illisible : {e}"))?
        .len();
    if taille > TAILLE_MAX {
        return Err("demande trop grande".to_owned());
    }
    let texte = std::fs::read(chemin).map_err(|e| format!("demande illisible : {e}"))?;
    serde_json::from_slice(&texte).map_err(|e| format!("demande illisible : {e}"))
}

/// Pourquoi l'exe ne doit pas être élevé, s'il y a une raison.
fn refus_avant_elevation(exe: &Path) -> Option<String> {
    let au_lancement = EMPREINTE.get().copied().flatten();
    if au_lancement.is_none() || au_lancement != empreinte(exe) {
        return Some("l'exe de l'appli a changé depuis son lancement : relance l'appli".to_owned());
    }
    dll_voisine(exe)
}

/// Un `.dll` dans le dossier de l'exe : Windows le chargerait dans la copie élevée.
fn dll_voisine(exe: &Path) -> Option<String> {
    let dll = std::fs::read_dir(exe.parent()?).ok()?.flatten().find(|e| {
        e.path()
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("dll"))
    });
    dll.map(|e| {
        format!(
            "un fichier {} est posé à côté de l'exe : aucune élévation tant qu'il est là",
            e.file_name().to_string_lossy()
        )
    })
}

/// Lance l'opération déclarée `nom` avec les droits administrateur, après l'accord de l'utilisateur dans la fenêtre
/// de Windows, et rend sa réponse. Bloque jusqu'à la fin : à appeler depuis une commande `async`.
///
/// # Errors
/// Une opération non déclarée, un refus (de l'utilisateur ou d'un garde-fou), un échec de l'opération : le message
/// est à montrer tel quel. Chaque essai est noté au journal.
pub fn executer_eleve(app: &AppHandle, nom: &str, demande: &Value) -> Result<Value, String> {
    let dossier = app.state::<Etat>().dossier.clone();
    let resultat = (|| {
        if trouver(nom).is_none() {
            return Err(format!("« {nom} » n'est pas une opération déclarée par l'appli"));
        }
        let exe = std::env::current_exe().map_err(|e| format!("exe introuvable : {e}"))?;
        if let Some(refus) = refus_avant_elevation(&exe) {
            return Err(refus);
        }
        let eleve = dossier.cache().join(DOSSIER_ELEVE);
        std::fs::create_dir_all(&eleve).map_err(|e| format!("{} : {e}", eleve.display()))?;
        let numero = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let lancement = Lancement {
            operation: nom.to_owned(),
            demande: eleve.join(format!("{numero}-demande.json")),
            reponse: eleve.join(format!("{numero}-reponse.json")),
        };
        let texte = serde_json::to_vec(demande).map_err(|e| e.to_string())?;
        donnees::ecrire_entier(&lancement.demande, &texte).map_err(|e| e.to_string())?;
        let issue = systeme::lancer_eleve(&exe, &parametres(&lancement)?, ATTENTE)
            .and_then(|()| lire_reponse(&lancement.reponse));
        let _ = std::fs::remove_file(&lancement.demande);
        let _ = std::fs::remove_file(&lancement.reponse);
        issue
    })();
    let bilan = match &resultat {
        Ok(_) => format!("« {nom} » : fait, avec les droits administrateur"),
        Err(e) => format!("« {nom} » : pas fait ({e})"),
    };
    journal::consigner(&dossier, "droits", &bilan);
    resultat
}

fn lire_reponse(chemin: &Path) -> Result<Value, String> {
    let valeur = lire_demande(chemin).map_err(|e| e.replace("demande", "réponse"))?;
    if let Some(ok) = valeur.get("ok") {
        return Ok(ok.clone());
    }
    Err(valeur
        .get("erreur")
        .and_then(Value::as_str)
        .unwrap_or("réponse illisible")
        .to_owned())
}

#[cfg(windows)]
mod systeme {
    use std::path::Path;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR};

    /// Lance l'exe élevé (« runas ») et attend sa fin.
    #[allow(unsafe_code)]
    pub fn lancer_eleve(exe: &Path, parametres: &str, attente: Duration) -> Result<(), String> {
        let verbe = HSTRING::from("runas");
        let fichier = HSTRING::from(exe.as_os_str());
        let parametres = HSTRING::from(parametres);
        // Le dossier de travail de la copie : celui de Windows, pas un dossier que l'utilisateur peut remplir.
        let systeme = std::env::var_os("SystemRoot").map_or_else(
            || std::path::PathBuf::from(r"C:\Windows\System32"),
            |r| std::path::PathBuf::from(r).join("System32"),
        );
        let dossier = HSTRING::from(systeme.as_os_str());
        let mut info = SHELLEXECUTEINFOW {
            cbSize: u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: PCWSTR(verbe.as_ptr()),
            lpFile: PCWSTR(fichier.as_ptr()),
            lpParameters: PCWSTR(parametres.as_ptr()),
            lpDirectory: PCWSTR(dossier.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let millisecondes = u32::try_from(attente.as_millis()).unwrap_or(u32::MAX);
        // SAFETY : `info` et les chaînes qu'il désigne vivent pendant l'appel ; la poignée du processus rendue est
        // attendue, lue puis fermée une seule fois.
        unsafe {
            if let Err(e) = ShellExecuteExW(&raw mut info) {
                return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
                    "refusé dans la fenêtre de Windows".to_owned()
                } else {
                    format!("élévation impossible : {e}")
                });
            }
            let processus = info.hProcess;
            if processus.is_invalid() {
                return Err("Windows n'a pas rendu le processus élevé".to_owned());
            }
            let fini = WaitForSingleObject(processus, millisecondes) == WAIT_OBJECT_0;
            let mut code = 1_u32;
            let lu = GetExitCodeProcess(processus, &raw mut code).is_ok();
            let _ = CloseHandle(processus);
            if !fini {
                return Err("l'opération n'a pas fini à temps".to_owned());
            }
            if !lu || code != 0 {
                return Err(format!("la copie élevée s'est arrêtée en erreur (code {code})"));
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod systeme {
    use std::path::Path;
    use std::time::Duration;

    pub fn lancer_eleve(_exe: &Path, _parametres: &str, _attente: Duration) -> Result<(), String> {
        Err("droits administrateur : Windows seulement".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doubler(demande: &Value) -> Result<Value, String> {
        demande
            .get("n")
            .and_then(Value::as_i64)
            .map(|n| serde_json::json!(n * 2))
            .ok_or_else(|| "n manquant".to_owned())
    }

    #[test]
    fn la_copie_repond_dans_son_fichier() {
        let _ = OPERATIONS.set(&[("doubler", doubler as Operation)]);
        let temp = tempfile::tempdir().unwrap();
        let eleve = temp.path().join(".Aria-Essai").join("cache").join("eleve");
        std::fs::create_dir_all(&eleve).unwrap();
        let lancement = Lancement {
            operation: "doubler".to_owned(),
            demande: eleve.join("1-demande.json"),
            reponse: eleve.join("1-reponse.json"),
        };
        std::fs::write(&lancement.demande, r#"{"n": 21}"#).unwrap();
        assert_eq!(executer_dans_la_copie(Ok(lancement.clone())), 0);
        assert_eq!(lire_reponse(&lancement.reponse), Ok(serde_json::json!(42)));

        std::fs::write(&lancement.demande, "{}").unwrap();
        assert_eq!(executer_dans_la_copie(Ok(lancement.clone())), 0);
        assert_eq!(lire_reponse(&lancement.reponse), Err("n manquant".to_owned()));

        let inconnue = Lancement {
            operation: "effacer-tout".to_owned(),
            ..lancement.clone()
        };
        assert_eq!(executer_dans_la_copie(Ok(inconnue)), 0);
        assert!(lire_reponse(&lancement.reponse).unwrap_err().contains("inconnue"));
        assert_eq!(executer_dans_la_copie(Err("refusé".to_owned())), 2);
    }

    #[test]
    fn une_dll_a_cote_de_l_exe_bloque() {
        let temp = tempfile::tempdir().unwrap();
        let exe = temp.path().join("Aria-Essai.exe");
        std::fs::write(&exe, "exe").unwrap();
        assert_eq!(dll_voisine(&exe), None);
        std::fs::write(temp.path().join("version.DLL"), "x").unwrap();
        assert!(dll_voisine(&exe).is_some_and(|r| r.contains("version.DLL")));
    }

    #[test]
    fn un_exe_qui_n_est_pas_celui_du_lancement_est_refuse() {
        prendre_empreinte();
        let temp = tempfile::tempdir().unwrap();
        let autre = temp.path().join("Aria-Essai.exe");
        std::fs::write(&autre, "un autre exe").unwrap();
        assert!(refus_avant_elevation(&autre).is_some_and(|r| r.contains("a changé")));
    }
}

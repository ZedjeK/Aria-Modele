//! L'instance unique suit le dossier de données. Le greffon de Tauri reconnaît l'appli à son identifiant : lancée dans
//! un autre profil que celui du compte Windows (`USERPROFILE` changé par `tools\essai-profil.ps1` ou
//! `tools\connexions.ps1`), elle ramenait l'appli installée au premier plan et s'arrêtait. Elle prend ici un
//! identifiant à part : les deux tournent côte à côte, et `--quitter` ne ferme que celle du même dossier.
//!
//! L'icône de notification et les raccourcis clavier globaux restent communs à la session de Windows : deux icônes
//! se montrent, et un raccourci déjà pris par l'une est annoncé pris à l'autre.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::Dossier;
use crate::ancienne_version::comparable;

/// L'identifiant de ce lancement : celui de l'appli, ou un identifiant à part pour des données hors du profil du
/// compte.
pub(super) fn identifiant(de_l_appli: &str, dossier: &Dossier) -> String {
    identifiant_selon(de_l_appli, dossier.racine(), profil_du_compte().as_deref())
}

/// Dans le profil du compte, ou si Windows ne le dit pas, l'identifiant ne change pas : une version de l'appli d'avant
/// ce module et celle-ci restent une seule instance.
fn identifiant_selon(de_l_appli: &str, racine: &Path, profil_du_compte: Option<&Path>) -> String {
    let profil = racine.parent().unwrap_or(racine);
    if profil_du_compte.is_none_or(|compte| comparable(compte) == comparable(profil)) {
        return de_l_appli.to_owned();
    }
    // Une empreinte, et non le chemin : le nom d'un verrou de Windows n'accepte pas de barre oblique inverse.
    let empreinte: String = Sha256::digest(comparable(racine))
        .iter()
        .take(8)
        .map(|octet| format!("{octet:02x}"))
        .collect();
    format!("{de_l_appli}.{empreinte}")
}

/// Le verrou de l'appli ouverte, vu d'un second lancement.
#[cfg(windows)]
pub(super) type Verrou = std::os::windows::io::OwnedHandle;
/// Rien ailleurs que sous Windows.
#[cfg(not(windows))]
pub(super) enum Verrou {}

/// L'appli est-elle déjà ouverte ? Demandé avant que ce lancement n'écrive ou ne démarre quoi que ce soit : le greffon
/// ne l'arrête que plus tard, pendant la construction de Tauri. À garder jusque-là : tant que le verrou rendu vit, le
/// greffon le trouve, même si l'appli s'est fermée entre-temps, et n'ouvre pas la fenêtre d'une appli sans préparation.
///
/// Le nom et les droits demandés sont ceux du greffon. Avec un autre nom, la réponse serait toujours non
/// (`tools\tester-squelettes.ps1` le verrait). Avec moins de droits, une appli ouverte en administrateur se verrait
/// d'ici et pas du greffon, qui laisserait ce lancement continuer.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(super) fn deja_ouverte(identifiant: &str) -> Option<Verrou> {
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::System::Threading::{MUTEX_ALL_ACCESS, OpenMutexW};
    use windows::core::HSTRING;

    let nom = HSTRING::from(format!("{identifiant}-sim"));
    // SAFETY : le nom vit jusqu'à la fin de l'appel.
    let verrou = unsafe { OpenMutexW(MUTEX_ALL_ACCESS, false, &nom) }.ok()?;
    // SAFETY : Windows vient de l'ouvrir pour ce lancement, et rien d'autre ne le ferme.
    Some(unsafe { Verrou::from_raw_handle(verrou.0) })
}

#[cfg(not(windows))]
pub(super) fn deja_ouverte(_identifiant: &str) -> Option<Verrou> {
    None
}

/// Le temps laissé à un second lancement pour transmettre ses arguments et s'arrêter.
pub(super) const FIN_D_UN_SECOND_LANCEMENT: Duration = Duration::from_secs(3);

/// L'appli qui se relance vient de rendre son verrou : attend qu'aucun second lancement ne le tienne encore, au plus
/// `limite`. Parti d'un double-clic juste avant, il le garde jusqu'à sa fin ([`deja_ouverte`]) : l'exe relancé le
/// trouverait, se croirait de trop, et plus rien ne serait ouvert. Vrai si le verrou est libre.
pub(super) fn attendre_le_verrou(identifiant: &str, limite: Duration) -> bool {
    let fin = Instant::now() + limite;
    while deja_ouverte(identifiant).is_some() {
        if Instant::now() >= fin {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    true
}

/// Le profil du compte, demandé à Windows : la variable `USERPROFILE` se change, pas lui.
#[cfg(windows)]
#[allow(unsafe_code)]
fn profil_du_compte() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Profile, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    // SAFETY : l'identifiant est une constante ; Windows alloue le chemin, libéré juste après sa copie.
    let chemin = unsafe { SHGetKnownFolderPath(&FOLDERID_Profile, KF_FLAG_DEFAULT, None) }.ok()?;
    // SAFETY : Windows vient d'écrire une chaîne UTF-16 terminée par un zéro.
    let texte = unsafe { chemin.to_string() }.ok();
    // SAFETY : le bloc vient de SHGetKnownFolderPath et n'est libéré qu'ici.
    unsafe { CoTaskMemFree(Some(chemin.0.cast())) };
    texte.map(PathBuf::from)
}

#[cfg(not(windows))]
fn profil_du_compte() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPLI: &str = "io.github.zedjek.aria-essai";

    #[test]
    fn dans_le_profil_du_compte_l_identifiant_ne_change_pas() {
        let compte = tempfile::tempdir().unwrap();
        let racine = compte.path().join(".Aria-Essai");
        assert_eq!(identifiant_selon(APPLI, &racine, Some(compte.path())), APPLI);
        // À la casse près, comme Windows, et avec un séparateur de trop.
        let autrement = PathBuf::from(format!("{}\\", compte.path().display()).to_uppercase());
        assert_eq!(identifiant_selon(APPLI, &racine, Some(&autrement)), APPLI);
    }

    #[test]
    fn sans_reponse_de_windows_l_identifiant_ne_change_pas() {
        assert_eq!(
            identifiant_selon(APPLI, Path::new(r"D:\essai\.Aria-Essai"), None),
            APPLI
        );
    }

    #[test]
    fn deux_profils_d_essai_sont_deux_instances() {
        let (compte, un, deux) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let dans = |profil: &Path| identifiant_selon(APPLI, &profil.join(".Aria-Essai"), Some(compte.path()));
        assert_ne!(dans(un.path()), APPLI);
        assert_ne!(dans(un.path()), dans(deux.path()));
        // Un nom que Windows accepte pour un verrou, une classe et une fenêtre.
        assert!(
            dans(un.path())
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        );
    }

    #[test]
    fn l_identifiant_ne_change_pas_quand_le_dossier_se_cree() {
        let (compte, profil) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // Le premier lancement crée le profil et le dossier ; `--quitter`, lancé ensuite, doit retrouver l'instance.
        let racine = profil.path().join("neuf").join(".Aria-Essai");
        let avant = identifiant_selon(APPLI, &racine, Some(compte.path()));
        std::fs::create_dir_all(&racine).unwrap();
        assert_eq!(identifiant_selon(APPLI, &racine, Some(compte.path())), avant);
    }

    /// L'appel du greffon : le verrou d'une appli qui s'ouvre, avec les droits de Windows par défaut ou ceux donnés.
    #[cfg(windows)]
    #[allow(unsafe_code)]
    fn ouvrir(appli: &str, droits: Option<&str>) -> windows::core::Result<Verrou> {
        use std::os::windows::io::FromRawHandle;

        use windows::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::HSTRING;

        let attributs = droits.map(|droits| {
            let mut descripteur = PSECURITY_DESCRIPTOR::default();
            // SAFETY : le texte et le descripteur vivent pendant l'appel ; Windows alloue le second, laissé à la fin du
            // test.
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    &HSTRING::from(droits),
                    SDDL_REVISION_1,
                    &raw mut descripteur,
                    None,
                )
            }
            .unwrap();
            SECURITY_ATTRIBUTES {
                nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap(),
                lpSecurityDescriptor: descripteur.0,
                bInheritHandle: false.into(),
            }
        });
        let nom = HSTRING::from(format!("{appli}-sim"));
        // SAFETY : le nom et les droits vivent jusqu'à la fin de l'appel.
        let verrou = unsafe { CreateMutexW(attributs.as_ref().map(std::ptr::from_ref), true, &nom) }?;
        // SAFETY : ce verrou vient d'être ouvert ici, et rien d'autre ne le ferme.
        Ok(unsafe { Verrou::from_raw_handle(verrou.0) })
    }

    #[cfg(windows)]
    #[test]
    fn un_second_lancement_voit_l_appli_ouverte_et_garde_sa_reponse() {
        let appli = format!("{APPLI}-{}-ouverte", std::process::id());
        assert!(deja_ouverte(&appli).is_none());
        let premiere = ouvrir(&appli, None).unwrap();
        let vue = deja_ouverte(&appli);
        assert!(vue.is_some());
        // Fermée pendant que le second lancement se prépare : le greffon trouve encore le verrou, et l'arrête.
        drop(premiere);
        assert!(deja_ouverte(&appli).is_some());
        drop(vue);
        assert!(deja_ouverte(&appli).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn la_relance_attend_qu_un_second_lancement_ait_fini() {
        let appli = format!("{APPLI}-{}-relance", std::process::id());
        assert!(attendre_le_verrou(&appli, Duration::ZERO), "rien à attendre");
        let premiere = ouvrir(&appli, None).unwrap();
        let seconde = deja_ouverte(&appli);
        // L'appli rend son verrou ; le second lancement le tient encore.
        drop(premiere);
        assert!(!attendre_le_verrou(&appli, Duration::from_millis(50)));
        std::thread::scope(|fils| {
            fils.spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                drop(seconde);
            });
            assert!(attendre_le_verrou(&appli, Duration::from_secs(20)));
        });
        assert!(deja_ouverte(&appli).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn une_appli_que_le_greffon_ne_voit_pas_ne_compte_pas_comme_ouverte() {
        // Ouverte en administrateur, l'appli ne laisse à un lancement ordinaire que le droit d'attendre son verrou.
        let appli = format!("{APPLI}-{}-elevee", std::process::id());
        let _premiere = ouvrir(&appli, Some("D:(A;;0x00100000;;;WD)")).unwrap();
        assert!(
            ouvrir(&appli, None).is_err(),
            "le greffon ne voit pas cette appli"
        );
        assert!(deja_ouverte(&appli).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn windows_connait_le_profil_du_compte() {
        let profil = profil_du_compte().unwrap();
        assert!(profil.is_absolute() && profil.is_dir(), "{}", profil.display());
    }
}

//! L'instance unique suit le dossier de données. Le greffon de Tauri reconnaît l'appli à son identifiant : lancée dans
//! un autre profil que celui du compte Windows (`USERPROFILE` changé par `tools\essai-profil.ps1` ou
//! `tools\connexions.ps1`), elle ramenait l'appli installée au premier plan et s'arrêtait. Elle prend ici un
//! identifiant à part : les deux tournent côte à côte, et `--quitter` ne ferme que celle du même dossier.
//!
//! L'icône de notification et les raccourcis clavier globaux restent communs à la session de Windows : deux icônes
//! se montrent, et un raccourci déjà pris par l'une est annoncé pris à l'autre.

use std::path::{Path, PathBuf};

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

    #[cfg(windows)]
    #[test]
    fn windows_connait_le_profil_du_compte() {
        let profil = profil_du_compte().unwrap();
        assert!(profil.is_absolute() && profil.is_dir(), "{}", profil.display());
    }
}

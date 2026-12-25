//! Un tour partagé entre processus. L'ancienne et la nouvelle version de l'appli se croisent pendant une relance, et une
//! copie de l'exe lancée avec une option peut écrire à côté de l'appli ouverte : un `Mutex` de Rust ne vaut que dans le
//! sien.
//!
//! C'est un verrou nommé de Windows, pas un fichier : rien ne reste dans le dossier de données, et il se libère seul quand
//! le processus qui le tient s'arrête, même en plantant.

use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::ancienne_version::comparable;

/// Le nom du verrou de `quoi` pour ce dossier. Il ne change pas d'une version de l'appli à l'autre : avec un autre nom, la
/// nouvelle n'attendrait pas l'ancienne.
pub(crate) fn nom(quoi: &str, dossier: &Path) -> String {
    // Une empreinte, et non le chemin : le nom d'un verrou de Windows n'accepte pas de barre oblique inverse.
    let empreinte: String = Sha256::digest(comparable(dossier))
        .iter()
        .take(16)
        .map(|octet| format!("{octet:02x}"))
        .collect();
    format!("Aria-{quoi}-{empreinte}")
}

/// Le tour pris. Rendu quand il disparaît, sur le fil qui l'a pris : Windows refuse qu'un autre le rende.
#[cfg(windows)]
pub(crate) struct Tour {
    verrou: std::os::windows::io::OwnedHandle,
    _reste_sur_son_fil: std::marker::PhantomData<*const ()>,
}
/// Rien ailleurs que sous Windows.
#[cfg(not(windows))]
pub(crate) enum Tour {}

/// Prend le tour, en attendant au plus `limite` qu'un autre processus le rende. `None` s'il ne le rend pas, ou si Windows
/// refuse le verrou : à l'appelant de dire ce qu'il fait sans lui.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn prendre(nom: &str, limite: Duration) -> Option<Tour> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        CreateMutexExW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows::core::HSTRING;

    // Le seul droit d'attendre, et non tous : une copie élevée et l'appli ouverte sans droits partagent le même verrou.
    // SAFETY : le nom vit jusqu'à la fin de l'appel.
    let verrou =
        unsafe { CreateMutexExW(None, &HSTRING::from(nom), 0, SYNCHRONIZATION_SYNCHRONIZE.0) }.ok()?;
    // SAFETY : Windows vient de l'ouvrir pour cet appel, et rien d'autre ne le ferme.
    let verrou = unsafe { OwnedHandle::from_raw_handle(verrou.0) };
    let limite = u32::try_from(limite.as_millis()).ok()?;
    // SAFETY : le verrou est ouvert, et le reste pendant l'attente.
    let attente = unsafe { WaitForSingleObject(HANDLE(verrou.as_raw_handle()), limite) };
    // Abandonné : celui qui le tenait s'est arrêté sans le rendre. Il est à nous.
    (attente == WAIT_OBJECT_0 || attente == WAIT_ABANDONED).then_some(Tour {
        verrou,
        _reste_sur_son_fil: std::marker::PhantomData,
    })
}

#[cfg(not(windows))]
pub(crate) fn prendre(_nom: &str, _limite: Duration) -> Option<Tour> {
    None
}

#[cfg(windows)]
impl Drop for Tour {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        use std::os::windows::io::AsRawHandle;

        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::ReleaseMutex;

        // SAFETY : le verrou est encore ouvert, et ce fil est celui qui l'a pris (`Tour` ne change pas de fil).
        let _ = unsafe { ReleaseMutex(HANDLE(self.verrou.as_raw_handle())) };
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Assez long pour un poste chargé, jamais atteint quand tout va bien.
    const LARGE: Duration = Duration::from_secs(20);

    #[test]
    fn un_tour_pris_se_refuse_puis_se_donne_une_fois_rendu() {
        let dossier = tempfile::tempdir().unwrap();
        let nom = nom("essai", dossier.path());
        let pris = prendre(&nom, LARGE).unwrap();
        let ailleurs = |limite| {
            std::thread::scope(|fils| fils.spawn(|| prendre(&nom, limite).is_some()).join().unwrap())
        };
        assert!(!ailleurs(Duration::from_millis(50)));
        drop(pris);
        assert!(ailleurs(LARGE));
    }

    #[test]
    fn un_tour_abandonne_se_reprend() {
        let dossier = tempfile::tempdir().unwrap();
        let nom = nom("essai", dossier.path());
        // Le verrou reste ouvert ici : sans cela, il disparaîtrait avec le fil au lieu d'être abandonné.
        let garde = prendre(&nom, LARGE).unwrap();
        drop(garde);
        std::thread::scope(|fils| {
            fils.spawn(|| std::mem::forget(prendre(&nom, LARGE).unwrap()))
                .join()
                .unwrap();
        });
        assert!(prendre(&nom, LARGE).is_some());
    }

    #[test]
    fn le_nom_suit_le_dossier_et_non_sa_casse() {
        let (un, deux) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert_ne!(nom("essai", un.path()), nom("essai", deux.path()));
        let autrement = std::path::PathBuf::from(un.path().to_string_lossy().to_uppercase());
        assert_eq!(nom("essai", un.path()), nom("essai", &autrement));
        assert!(!nom("essai", un.path()).contains('\\'));
    }
}

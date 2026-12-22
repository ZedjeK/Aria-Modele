//! Le rappel de l'appli à l'ouverture de sa fenêtre principale (`Appli::sur_ouverture`).
//!
//! Il tourne sur un fil à part, un par ouverture : la fenêtre s'affiche sans l'attendre, et il peut appeler
//! `icone::changer`, qui passe par le fil de l'interface, sans que l'un attende l'autre.

use std::cell::Cell;
use std::sync::Arc;
use std::thread::JoinHandle;

use tauri::{AppHandle, Manager};

use super::FENETRE;

/// Ce que l'appli fait quand sa fenêtre s'ouvre.
pub(super) type Rappel<A> = Arc<dyn Fn(&A) + Send + Sync>;

thread_local! {
    /// Vrai sur le fil d'un rappel : s'il ramène lui-même la fenêtre, il n'est pas rappelé, sans quoi il le serait
    /// sans fin.
    static DANS_LE_RAPPEL: Cell<bool> = const { Cell::new(false) };
}

/// Le rappel déclaré par l'appli, s'il y en a un. `A` : l'appli (`AppHandle`), ou un témoin dans les tests.
pub(super) struct Ouverture<A>(Option<Rappel<A>>);

impl<A: Clone + Send + 'static> Ouverture<A> {
    pub(super) fn new(rappel: Option<Rappel<A>>) -> Self {
        Self(rappel)
    }

    /// La fenêtre `etiquette` vient de s'ouvrir, ou de revenir devant. Rend le fil du rappel ; rien si l'appli n'en a pas,
    /// ou si ce n'est pas la fenêtre principale (la proposition d'installation).
    fn annoncer(&self, app: &A, etiquette: &str) -> Option<JoinHandle<()>> {
        if etiquette != FENETRE || DANS_LE_RAPPEL.get() {
            return None;
        }
        let (rappel, app) = (self.0.clone()?, app.clone());
        Some(std::thread::spawn(move || {
            DANS_LE_RAPPEL.set(true);
            rappel(&app);
        }))
    }
}

/// Appelle le rappel de l'appli pour la fenêtre `etiquette`, sans l'attendre.
pub(super) fn annoncer(app: &AppHandle, etiquette: &str) {
    if let Some(ouverture) = app.try_state::<Ouverture<AppHandle>>() {
        let _fil = ouverture.annoncer(app, etiquette);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use super::super::installation::FENETRE_INSTALLATION;
    use super::*;

    /// Une ouverture dont le rappel note chaque appel.
    fn temoin() -> (Ouverture<()>, Receiver<()>) {
        let (appels, recus) = channel();
        let appels = Mutex::new(appels);
        let rappel: Rappel<()> = Arc::new(move |()| {
            let _ = appels.lock().unwrap_or_else(PoisonError::into_inner).send(());
        });
        (Ouverture::new(Some(rappel)), recus)
    }

    #[test]
    fn chaque_ouverture_appelle_le_rappel() {
        let (ouverture, recus) = temoin();
        for _ in 0..2 {
            ouverture.annoncer(&(), FENETRE).unwrap().join().unwrap();
        }
        assert_eq!(recus.try_iter().count(), 2);
    }

    #[test]
    fn la_proposition_d_installation_ne_l_appelle_pas() {
        let (ouverture, recus) = temoin();
        let fil = ouverture.annoncer(&(), FENETRE_INSTALLATION);
        assert!(fil.is_none());
        assert_eq!(recus.try_iter().count(), 0);
    }

    #[test]
    fn sans_rappel_une_ouverture_ne_fait_rien() {
        assert!(Ouverture::<()>::new(None).annoncer(&(), FENETRE).is_none());
    }

    #[test]
    fn un_rappel_lent_ne_retient_pas_la_fenetre() {
        let (suite, attente) = channel();
        let (bilan, recu) = channel();
        let (attente, bilan) = (Mutex::new(attente), Mutex::new(bilan));
        let rappel: Rappel<()> = Arc::new(move |()| {
            let attente = attente.lock().unwrap_or_else(PoisonError::into_inner);
            let libere = attente.recv_timeout(Duration::from_secs(5)).is_ok();
            let _ = bilan.lock().unwrap_or_else(PoisonError::into_inner).send(libere);
        });
        let fil = Ouverture::new(Some(rappel)).annoncer(&(), FENETRE).unwrap();
        // Le rappel n'est libéré qu'ici : s'il retenait la fenêtre, il aurait attendu pour rien.
        let _ = suite.send(());
        fil.join().unwrap();
        assert!(recu.recv().unwrap(), "la fenêtre a attendu la fin du rappel");
    }

    /// Un rappel qui ramène lui-même la fenêtre, comme s'il appelait `fenetre::ramener`.
    #[derive(Clone)]
    struct Ramene {
        ouverture: Arc<OnceLock<Ouverture<Ramene>>>,
        appels: Sender<()>,
        rappele: Sender<bool>,
    }

    #[test]
    fn un_rappel_qui_ramene_la_fenetre_n_est_pas_rappele() {
        let (appels, recus) = channel();
        let (rappele, relances) = channel();
        let app = Ramene {
            ouverture: Arc::default(),
            appels,
            rappele,
        };
        let deja = std::sync::atomic::AtomicU32::new(0);
        let rappel: Rappel<Ramene> = Arc::new(move |app| {
            let _ = app.appels.send(());
            // Borné : sans garde, le rappel se rappellerait sans fin.
            if deja.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 3 {
                let relance = app.ouverture.get().and_then(|o| o.annoncer(app, FENETRE));
                let _ = app.rappele.send(relance.is_some());
            }
        });
        assert!(app.ouverture.set(Ouverture::new(Some(rappel))).is_ok());
        let fil = app.ouverture.get().unwrap().annoncer(&app, FENETRE);
        fil.unwrap().join().unwrap();
        assert!(!relances.recv().unwrap(), "le rappel s'est rappelé lui-même");
        assert_eq!(recus.try_iter().count(), 1);
    }
}

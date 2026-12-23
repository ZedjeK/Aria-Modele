//! Ce que l'arrêt de l'appli attend, [`LIMITE`] au plus : rien ne la retient ouverte plus longtemps.
//!
//! - Son rappel (`Appli::avant_de_quitter`) : elle y remet en place ce qu'elle a changé ailleurs (un réglage de la carte
//!   graphique, des ventilateurs) et arrête ce qu'elle a lancé. Il tourne sur un fil à part.
//! - Le remplacement de ses fichiers par une mise à jour ou une installation, s'il a commencé ([`Arret`]).

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::Etat;
use crate::journal;

/// Ce que l'appli fait avant de s'arrêter.
pub(super) type Rappel<A> = Arc<dyn Fn(&A) + Send + Sync>;

/// Le temps que l'arrêt attend. À la fermeture de la session, Windows donne cinq secondes à une appli, puis l'arrête.
const LIMITE: Duration = Duration::from_secs(4);

/// Le rappel déclaré par l'appli, s'il y en a un. `A` : l'appli (`AppHandle`), ou un témoin dans les tests.
pub(super) struct Fermeture<A> {
    rappel: Option<Rappel<A>>,
    /// Déjà joué pour cet arrêt. Tenu pendant que le rappel tourne : un second arrêt demandé en même temps l'attend.
    joue: Mutex<bool>,
}

impl<A: Clone + Send + 'static> Fermeture<A> {
    pub(super) fn new(rappel: Option<Rappel<A>>) -> Self {
        Self {
            rappel,
            joue: Mutex::new(false),
        }
    }

    /// Joue le rappel une seule fois, et l'attend au plus `limite`. L'erreur dit pourquoi il n'a pas fini.
    fn jouer(&self, app: &A, limite: Duration) -> Result<(), String> {
        let Some(rappel) = self.rappel.clone() else {
            return Ok(());
        };
        let mut joue = self.joue.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut *joue, true) {
            return Ok(());
        }
        let (fini, attente) = channel();
        let app = app.clone();
        std::thread::spawn(move || {
            rappel(&app);
            let _ = fini.send(());
        });
        attente.recv_timeout(limite).map_err(|raison| match raison {
            RecvTimeoutError::Timeout => format!(
                "ce que l'appli remet en place n'a pas fini en {} s : arrêt quand même",
                limite.as_secs()
            ),
            RecvTimeoutError::Disconnected => {
                "ce que l'appli remet en place s'est interrompu : arrêt quand même".to_owned()
            }
        })
    }

    /// La relance a échoué et l'appli reste ouverte : son arrêt, plus tard, jouera de nouveau le rappel.
    fn reprendre(&self) {
        *self.joue.lock().unwrap_or_else(PoisonError::into_inner) = false;
    }
}

/// L'arrêt de l'appli et le remplacement de ses fichiers ne se croisent pas : coupé en route, il laisserait une appli à
/// moitié remplacée. L'arrêt laisse donc finir celui qui a commencé ; une fois l'arrêt demandé, rien ne se remplace ni ne
/// se relance plus.
#[derive(Default)]
pub(super) struct Arret {
    etat: Mutex<EtatArret>,
    fini: Condvar,
}

#[derive(Default)]
struct EtatArret {
    demande: bool,
    remplacements: u32,
}

/// Un remplacement en cours, de la première écriture à la relance : l'arrêt attend qu'il disparaisse.
pub(super) struct Remplacement<'a>(&'a Arret);

impl Arret {
    fn etat(&self) -> MutexGuard<'_, EtatArret> {
        self.etat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Refusé si l'appli se ferme déjà.
    pub(super) fn commencer_un_remplacement(&self) -> Result<Remplacement<'_>, String> {
        let mut etat = self.etat();
        if etat.demande {
            return Err("l'appli se ferme".to_owned());
        }
        etat.remplacements += 1;
        Ok(Remplacement(self))
    }

    /// Demande l'arrêt ; vrai si un remplacement est en cours.
    pub(super) fn demander(&self) -> bool {
        let mut etat = self.etat();
        etat.demande = true;
        etat.remplacements > 0
    }

    /// Attend la fin du remplacement en cours, au plus `limite`. Faux s'il n'a pas fini.
    fn attendre_le_remplacement(&self, limite: Duration) -> bool {
        let (etat, _) = self
            .fini
            .wait_timeout_while(self.etat(), limite, |etat| etat.remplacements > 0)
            .unwrap_or_else(PoisonError::into_inner);
        etat.remplacements == 0
    }
}

impl Drop for Remplacement<'_> {
    fn drop(&mut self) {
        let mut etat = self.0.etat();
        etat.remplacements = etat.remplacements.saturating_sub(1);
        self.0.fini.notify_all();
    }
}

/// L'arrêt de l'appli est-il demandé ?
pub(super) fn arret_demande(app: &AppHandle) -> bool {
    app.try_state::<Arret>().is_some_and(|arret| arret.etat().demande)
}

/// L'appli s'arrête. Ses fenêtres s'effacent d'abord s'il y a quelque chose à attendre : elles ne répondraient plus.
pub(super) fn a_l_arret(app: &AppHandle) {
    let fin = Instant::now() + LIMITE;
    let arret = app.state::<Arret>();
    let remplacement = arret.demander();
    let rappel = app
        .try_state::<Fermeture<AppHandle>>()
        .is_some_and(|fermeture| fermeture.rappel.is_some());
    if rappel || remplacement {
        for fenetre in app.webview_windows().into_values() {
            let _ = fenetre.hide();
        }
    }
    avant_la_relance(app);
    if !arret.attendre_le_remplacement(fin.saturating_duration_since(Instant::now())) {
        let retard = format!(
            "le remplacement des fichiers de l'appli n'a pas fini en {} s : arrêt quand même",
            LIMITE.as_secs()
        );
        journal::consigner(&app.state::<Etat>().dossier, "arrêt", &retard);
    }
}

/// L'appli va lancer celle qui la remplace : le rappel passe avant, sans quoi l'ancienne remettrait en place ce que la
/// nouvelle vient de régler. L'arrêt qui suit ne le rejoue pas.
pub(super) fn avant_la_relance(app: &AppHandle) {
    let Some(fermeture) = app.try_state::<Fermeture<AppHandle>>() else {
        return;
    };
    if let Err(raison) = fermeture.jouer(app, LIMITE) {
        journal::consigner(&app.state::<Etat>().dossier, "arrêt", &raison);
    }
}

/// La relance a échoué : l'appli reste ouverte.
pub(super) fn relance_ratee(app: &AppHandle) {
    if let Some(fermeture) = app.try_state::<Fermeture<AppHandle>>() {
        fermeture.reprendre();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use super::*;

    /// Assez long pour un fil qui démarre sur un poste chargé, jamais atteint quand tout va bien.
    const LARGE: Duration = Duration::from_secs(20);

    /// Un compteur d'appels, que le rappel augmente après `duree`.
    fn compter(duree: Duration) -> (Arc<AtomicUsize>, Fermeture<()>) {
        let appels = Arc::new(AtomicUsize::new(0));
        let vus = Arc::clone(&appels);
        let rappel: Rappel<()> = Arc::new(move |()| {
            std::thread::sleep(duree);
            vus.fetch_add(1, Ordering::SeqCst);
        });
        (appels, Fermeture::new(Some(rappel)))
    }

    #[test]
    fn l_arret_attend_la_fin_du_rappel() {
        let (appels, fermeture) = compter(Duration::from_millis(50));
        assert_eq!(fermeture.jouer(&(), LARGE), Ok(()));
        assert_eq!(appels.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn un_rappel_bloque_ne_retient_pas_l_appli_ouverte() {
        let (liberer, attente) = channel::<()>();
        let attente = Mutex::new(attente);
        let rappel: Rappel<()> = Arc::new(move |()| {
            let _ = attente.lock().unwrap_or_else(PoisonError::into_inner).recv();
        });
        let debut = Instant::now();
        let refus = Fermeture::new(Some(rappel))
            .jouer(&(), Duration::from_millis(50))
            .unwrap_err();
        assert!(debut.elapsed() < LARGE);
        assert!(refus.contains("n'a pas fini"), "{refus}");
        drop(liberer);
    }

    #[test]
    fn un_rappel_qui_plante_ne_retient_pas_l_appli_ouverte() {
        let rappel: Rappel<()> = Arc::new(|()| panic!("essai : le rappel plante"));
        let refus = Fermeture::new(Some(rappel)).jouer(&(), LARGE).unwrap_err();
        assert!(refus.contains("s'est interrompu"), "{refus}");
    }

    #[test]
    fn la_relance_puis_l_arret_ne_le_jouent_qu_une_fois() {
        let (appels, fermeture) = compter(Duration::ZERO);
        for _ in 0..2 {
            assert_eq!(fermeture.jouer(&(), LARGE), Ok(()));
        }
        assert_eq!(appels.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn apres_une_relance_ratee_l_arret_le_rejoue() {
        let (appels, fermeture) = compter(Duration::ZERO);
        assert_eq!(fermeture.jouer(&(), LARGE), Ok(()));
        fermeture.reprendre();
        assert_eq!(fermeture.jouer(&(), LARGE), Ok(()));
        assert_eq!(appels.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn un_second_arret_attend_le_rappel_du_premier() {
        let (appels, fermeture) = compter(Duration::from_millis(200));
        std::thread::scope(|fils| {
            for _ in 0..2 {
                fils.spawn(|| {
                    assert_eq!(fermeture.jouer(&(), LARGE), Ok(()));
                    // Aucun des deux arrêts ne passe avant que le rappel ait fini.
                    assert_eq!(appels.load(Ordering::SeqCst), 1);
                });
            }
        });
    }

    #[test]
    fn sans_rappel_l_arret_n_attend_rien() {
        assert_eq!(Fermeture::<()>::new(None).jouer(&(), Duration::ZERO), Ok(()));
    }

    #[test]
    fn l_arret_attend_la_fin_du_remplacement_commence() {
        let arret = Arret::default();
        let fini = AtomicUsize::new(0);
        std::thread::scope(|fils| {
            let remplacement = arret.commencer_un_remplacement().unwrap();
            assert!(arret.demander(), "un remplacement est en cours");
            let fini = &fini;
            fils.spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                fini.store(1, Ordering::SeqCst);
                drop(remplacement);
            });
            assert!(arret.attendre_le_remplacement(LARGE));
            assert_eq!(fini.load(Ordering::SeqCst), 1);
        });
    }

    #[test]
    fn un_remplacement_bloque_ne_retient_pas_l_appli_ouverte() {
        let arret = Arret::default();
        let _remplacement = arret.commencer_un_remplacement().unwrap();
        assert!(arret.demander());
        assert!(!arret.attendre_le_remplacement(Duration::from_millis(50)));
    }

    #[test]
    fn une_fois_l_arret_demande_rien_ne_se_remplace_plus() {
        let arret = Arret::default();
        drop(arret.commencer_un_remplacement().unwrap());
        assert!(!arret.demander(), "le remplacement a fini");
        assert!(arret.attendre_le_remplacement(Duration::ZERO));
        let refus = arret.commencer_un_remplacement().map(|_| ()).unwrap_err();
        assert_eq!(refus, "l'appli se ferme");
    }
}

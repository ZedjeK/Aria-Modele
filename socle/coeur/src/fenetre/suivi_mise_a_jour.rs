//! Le téléchargement d'une mise à jour, suivi et annulable. Le réseau se lit sur un fil à part, qui ne touche à aucun
//! fichier : une annulation répond tout de suite, même quand le serveur se tait, et ne laisse rien derrière elle.

use std::io::{self, Cursor, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::Duration;

use tauri::AppHandle;

use crate::fenetre::taches::{self, Tache};

/// Ce que dit une mise à jour arrêtée par l'utilisateur.
pub(super) const ANNULEE: &str = "mise à jour annulée ; rien n'a changé";

/// Ce qu'une mise à jour montre en route, et l'arrêt qu'on peut lui demander.
pub(super) trait Suivi {
    /// Montre ce qui se fait et où on en est (entre 0 et 1, ou `None` si la durée est inconnue). Plus après
    /// [`Suivi::clore`].
    fn avancer(&mut self, progression: Option<f64>, detail: &str);

    /// L'utilisateur a-t-il demandé l'annulation ? La réponse ne change plus après [`Suivi::clore`].
    fn annulee(&self) -> bool;

    /// Fin du travail qui s'annule, réussi ou non. Une annulation demandée avant compte, même si le travail venait
    /// d'aboutir ; après, elle est refusée. Un second appel ne fait rien.
    fn clore(&mut self, issue: Result<&str, &str>);
}

/// Le suivi dans la fenêtre : une tâche du socle, que le dialogue reconnaît à son libellé. Elle commence au premier
/// pas : une mise à jour refusée d'emblée (appli occupée) n'en montre aucune.
pub(super) struct ParTache {
    app: AppHandle,
    libelle: String,
    tache: Option<Tache>,
    annulee: bool,
}

impl ParTache {
    pub(super) fn new(app: &AppHandle, libelle: String) -> Self {
        Self {
            app: app.clone(),
            libelle,
            tache: None,
            annulee: false,
        }
    }
}

impl Suivi for ParTache {
    fn avancer(&mut self, progression: Option<f64>, detail: &str) {
        self.tache
            .get_or_insert_with(|| taches::commencer(&self.app, &self.libelle))
            .avancer(progression, detail);
    }

    fn annulee(&self) -> bool {
        self.tache.as_ref().map_or(self.annulee, Tache::annulee)
    }

    fn clore(&mut self, issue: Result<&str, &str>) {
        if let Some(tache) = self.tache.take() {
            self.annulee = tache.clore(issue.map(str::to_owned).map_err(str::to_owned));
        }
    }
}

/// Le suivi de la copie élevée : ni fenêtre où montrer, ni « Annuler ».
#[cfg(any(feature = "droits", test))]
pub(super) struct Muet;

#[cfg(any(feature = "droits", test))]
impl Suivi for Muet {
    fn avancer(&mut self, _progression: Option<f64>, _detail: &str) {}

    fn annulee(&self) -> bool {
        false
    }

    fn clore(&mut self, _issue: Result<&str, &str>) {}
}

/// Ouvre le téléchargement et rend ce qui s'y lit, ou pourquoi le serveur ne le donne pas. Appelée sur le fil du
/// réseau.
pub(super) type Source = Box<dyn FnOnce() -> Result<Box<dyn Read>, String> + Send>;

/// Des octets reçus, ou pourquoi il n'y en aura plus. Le premier, vide, dit que le serveur a répondu.
type Morceau = Result<Vec<u8>, String>;

const TAILLE_MORCEAU: usize = 64 * 1024;

/// Les morceaux reçus d'avance : au-delà, le réseau attend que le disque suive.
const AVANCE: usize = 8;

/// Le temps entre deux regards sur l'annulation, quand le serveur se tait.
const REGARD: Duration = Duration::from_millis(100);

/// Le fil du réseau : il ne connaît que la source et le canal. Une fois le téléchargement abandonné, il finit au
/// morceau suivant, ou au délai de la source si elle se tait.
fn lire(source: Source, envoi: &SyncSender<Morceau>) {
    let mut lecture = match source() {
        Ok(lecture) => lecture,
        Err(raison) => {
            let _ = envoi.send(Err(raison));
            return;
        }
    };
    let mut morceau = Ok(Vec::new());
    loop {
        let dernier = morceau.is_err();
        if envoi.send(morceau).is_err() || dernier {
            return;
        }
        let mut tampon = vec![0; TAILLE_MORCEAU];
        morceau = match lecture.read(&mut tampon) {
            Ok(0) => return,
            Ok(lus) => {
                tampon.truncate(lus);
                Ok(tampon)
            }
            Err(e) => Err(e.to_string()),
        };
    }
}

/// Le zip qui arrive : il se lit comme un fichier, montre chaque pour cent de plus et s'arrête à l'annulation.
pub(super) struct Flux<'a> {
    morceaux: Receiver<Morceau>,
    reste: Cursor<Vec<u8>>,
    taille: u64,
    recu: u64,
    montre: Option<u32>,
    suivi: &'a mut dyn Suivi,
}

impl<'a> Flux<'a> {
    /// Ouvre la source sur son fil et attend sa réponse. `taille` : le nombre d'octets annoncé.
    pub(super) fn ouvrir(source: Source, taille: u64, suivi: &'a mut dyn Suivi) -> Result<Self, String> {
        let (envoi, morceaux) = mpsc::sync_channel(AVANCE);
        thread::Builder::new()
            .name("mise-a-jour".to_owned())
            .spawn(move || lire(source, &envoi))
            .map_err(|e| e.to_string())?;
        let mut flux = Self {
            morceaux,
            reste: Cursor::default(),
            taille,
            recu: 0,
            montre: None,
            suivi,
        };
        flux.suivant()?.ok_or_else(|| "aucune réponse".to_owned())?;
        Ok(flux)
    }

    /// Le morceau suivant ; rien à la fin.
    fn suivant(&mut self) -> Result<Option<Vec<u8>>, String> {
        loop {
            if self.suivi.annulee() {
                return Err(ANNULEE.to_owned());
            }
            match self.morceaux.recv_timeout(REGARD) {
                Ok(morceau) => return morceau.map(Some),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
            }
        }
    }

    fn montrer(&mut self, lus: usize) {
        self.recu = self.recu.saturating_add(lus as u64);
        let pourcent = self.recu.saturating_mul(100) / self.taille.max(1);
        let pourcent = u32::try_from(pourcent).unwrap_or(100).min(100);
        if self.montre != Some(pourcent) {
            self.montre = Some(pourcent);
            self.suivi
                .avancer(Some(f64::from(pourcent) / 100.0), "téléchargement");
        }
    }
}

impl Read for Flux<'_> {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        loop {
            let lus = self.reste.read(tampon)?;
            if lus > 0 || tampon.is_empty() {
                return Ok(lus);
            }
            let Some(morceau) = self.suivant().map_err(io::Error::other)? else {
                return Ok(0);
            };
            self.montrer(morceau.len());
            self.reste = Cursor::new(morceau);
        }
    }
}

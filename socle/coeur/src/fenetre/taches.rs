//! Les tâches longues : une opération qui peut durer montre sa progression, s'annule, et ne fige jamais la fenêtre
//! (contrat, « Tâches longues »). L'appli lance son travail sur un fil à part et le suit par une [`Tache`] :
//!
//! ```ignore
//! let tache = taches::commencer(&app, "Analyse des fichiers");
//! for (i, fichier) in fichiers.iter().enumerate() {
//!     if tache.annulee() {
//!         return tache.finir(Err("annulée".to_owned()));
//!     }
//!     tache.avancer(Some(i as f64 / fichiers.len() as f64), fichier);
//! }
//! tache.finir(Ok("12 fichiers analysés".to_owned()));
//! ```
//!
//! [`suivre`] fait de même pour un travail d'un seul tenant, sans progression connue.
//!
//! L'appli dit de chaque tâche, à n'importe quel moment, comment elle se montre : [`Tache::en_grand`] (l'écran « en
//! cours », sur toute l'appli), [`Tache::lecture_seule`] et [`Tache::sans_annulation`].
//!
//! Chaque changement part vers l'interface par l'événement « tache », et une fenêtre qui s'ouvre demande les tâches
//! déjà lancées ; tant qu'une tâche tourne, l'icône de notification porte la pastille cyan.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::icone;

/// L'événement envoyé à l'interface à chaque changement d'une tâche.
pub const EVENEMENT: &str = "tache";

/// Où en est une tâche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Etape {
    EnCours,
    Finie,
    Annulee,
    Echec,
}

/// Ce que l'interface reçoit d'une tâche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Avancement {
    pub id: u64,
    pub libelle: String,
    /// Entre 0 et 1 ; `None` tant que la durée est inconnue (barre indéterminée).
    pub progression: Option<f64>,
    pub detail: String,
    pub etape: Etape,
    /// Quand elle a commencé, en millisecondes depuis 1970, comme `Date.now()` dans l'interface.
    pub debut: u64,
    /// L'opération sait s'arrêter en route : « Annuler » se montre.
    pub annulable: bool,
    /// Elle ne fait que lire : l'écran « en cours » le dit.
    pub lecture_seule: bool,
    /// Elle se montre sur toute l'appli, pas seulement dans son panneau.
    pub en_grand: bool,
}

/// Une tâche en cours : ce que l'interface en sait, et la demande d'annulation.
struct Suivie {
    avancement: Avancement,
    annulee: Arc<AtomicBool>,
}

/// Les tâches en cours, partagées entre les commandes.
#[derive(Default)]
pub struct Taches {
    suivante: AtomicU64,
    en_cours: Mutex<BTreeMap<u64, Suivie>>,
}

/// L'heure, en millisecondes depuis 1970.
fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |ecoule| u64::try_from(ecoule.as_millis()).unwrap_or(u64::MAX))
}

impl Taches {
    fn verrou(&self) -> MutexGuard<'_, BTreeMap<u64, Suivie>> {
        self.en_cours.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Inscrit une tâche en cours ; rend ce que l'interface en reçoit, et son drapeau d'annulation.
    fn inscrire(&self, libelle: &str) -> (Avancement, Arc<AtomicBool>) {
        let avancement = Avancement {
            id: self.suivante.fetch_add(1, Ordering::SeqCst) + 1,
            libelle: libelle.to_owned(),
            progression: None,
            detail: String::new(),
            etape: Etape::EnCours,
            debut: maintenant(),
            annulable: true,
            lecture_seule: false,
            en_grand: false,
        };
        let annulee = Arc::new(AtomicBool::new(false));
        let suivie = Suivie {
            avancement: avancement.clone(),
            annulee: Arc::clone(&annulee),
        };
        self.verrou().insert(avancement.id, suivie);
        (avancement, annulee)
    }

    /// Change une tâche en cours et rend ce que l'interface en reçoit ; rien si elle est finie.
    fn changer(&self, id: u64, changement: impl FnOnce(&mut Avancement)) -> Option<Avancement> {
        let mut en_cours = self.verrou();
        let avancement = &mut en_cours.get_mut(&id)?.avancement;
        changement(avancement);
        Some(avancement.clone())
    }

    /// Lève le drapeau d'annulation d'une tâche en cours ; `false` si elle n'est pas (ou plus) en cours, ou ne s'annule
    /// pas.
    fn annuler(&self, id: u64) -> bool {
        self.verrou()
            .get(&id)
            .filter(|suivie| suivie.avancement.annulable)
            .map(|suivie| suivie.annulee.store(true, Ordering::SeqCst))
            .is_some()
    }

    /// Retire une tâche finie : son dernier état, et vrai si son annulation avait été demandée. Sous le même verrou que
    /// [`Taches::annuler`] : une demande arrive avant et compte, ou après et elle est refusée.
    fn retirer(&self, id: u64) -> Option<(Avancement, bool)> {
        let suivie = self.verrou().remove(&id)?;
        Some((suivie.avancement, suivie.annulee.load(Ordering::SeqCst)))
    }

    /// Les tâches en cours, la plus ancienne d'abord.
    fn liste(&self) -> Vec<Avancement> {
        self.verrou()
            .values()
            .map(|suivie| suivie.avancement.clone())
            .collect()
    }
}

/// Une tâche en cours. La lâcher sans [`Tache::finir`] (une erreur remontée par `?`, une panique) la montre interrompue,
/// en échec : son travail n'est pas allé au bout.
pub struct Tache {
    app: AppHandle,
    id: u64,
    annulee: Arc<AtomicBool>,
}

/// Dit à l'interface où en est une tâche.
fn envoyer(app: &AppHandle, avancement: Avancement) {
    let _ = app.emit(EVENEMENT, avancement);
}

/// L'icône dit ce qui tourne : la pastille cyan tant qu'une tâche est en cours.
fn montrer_dans_l_icone(app: &AppHandle) {
    let en_cours = app.state::<Taches>().liste();
    let libelles: Vec<String> = en_cours.into_iter().map(|tache| tache.libelle).collect();
    icone::changer(app, |etat| {
        etat.en_cours = (!libelles.is_empty()).then(|| libelles.join(", "));
    });
}

/// Commence une tâche et la montre : dans le panneau qui l'a lancée, avec « Annuler ».
pub fn commencer(app: &AppHandle, libelle: &str) -> Tache {
    let (avancement, annulee) = app.state::<Taches>().inscrire(libelle);
    let tache = Tache {
        app: app.clone(),
        id: avancement.id,
        annulee,
    };
    envoyer(app, avancement);
    montrer_dans_l_icone(app);
    tache
}

/// Mène `travail` dans une tâche, du début à la fin : pour une opération qui ne sait pas dire où elle en est. La tâche
/// finit comme lui ; en échec, elle montre sa raison.
///
/// ```ignore
/// taches::suivre(&app, "Point de restauration", |tache| {
///     tache.en_grand();
///     tache.sans_annulation();
///     creer_le_point()
/// })
/// ```
///
/// # Errors
/// Celle de `travail`.
pub fn suivre<T>(
    app: &AppHandle,
    libelle: &str,
    travail: impl FnOnce(&Tache) -> Result<T, String>,
) -> Result<T, String> {
    let tache = commencer(app, libelle);
    let issue = travail(&tache);
    tache.finir(issue.as_ref().map(|_| String::new()).map_err(Clone::clone));
    issue
}

impl Tache {
    fn changer(&self, changement: impl FnOnce(&mut Avancement)) {
        if let Some(avancement) = self.app.state::<Taches>().changer(self.id, changement) {
            envoyer(&self.app, avancement);
        }
    }

    /// L'identifiant de la tâche, que l'interface passe à `annuler_tache`.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Montre la progression (entre 0 et 1, ou `None` si elle est inconnue) et ce qui se fait.
    pub fn avancer(&self, progression: Option<f64>, detail: &str) {
        self.changer(|avancement| {
            avancement.progression = progression.map(|p| p.clamp(0.0, 1.0));
            detail.clone_into(&mut avancement.detail);
        });
    }

    /// Montre la tâche sur toute l'appli : l'écran « en cours » couvre la page dès que l'opération dure plus d'une
    /// seconde, et l'utilisateur peut la laisser continuer en arrière-plan. Pour une opération qu'il attend, jamais
    /// pour un travail qui tourne pendant qu'il fait autre chose (un téléchargement, une sauvegarde quotidienne).
    pub fn en_grand(&self) {
        self.changer(|avancement| avancement.en_grand = true);
    }

    /// L'opération ne modifie rien sur le PC : l'écran « en cours » le dit.
    pub fn lecture_seule(&self) {
        self.changer(|avancement| avancement.lecture_seule = true);
    }

    /// L'opération ne sait pas, ou plus, s'arrêter en route : « Annuler » ne se montre pas. Une demande arrivée juste
    /// avant compte encore : relis [`Tache::annulee`] avant le pas qui ne se défait pas.
    pub fn sans_annulation(&self) {
        self.changer(|avancement| avancement.annulable = false);
    }

    /// L'utilisateur a-t-il demandé l'annulation ? À lire entre deux pas : le travail s'arrête proprement.
    pub fn annulee(&self) -> bool {
        self.annulee.load(Ordering::SeqCst)
    }

    /// Termine la tâche : réussie (avec son bilan), annulée ou en échec (avec la raison).
    pub fn finir(self, issue: Result<String, String>) {
        self.terminer(|_| issue);
    }

    /// Comme [`Tache::finir`], sauf qu'une annulation demandée avant compte même si le travail venait d'aboutir ; après,
    /// elle est refusée. Vrai si la tâche finit annulée : l'appelant fait ce que l'interface montre.
    pub(super) fn clore(self, issue: Result<String, String>) -> bool {
        self.terminer(|annulee| if annulee { laissee() } else { issue })
    }

    /// Retire la tâche et montre sa fin. `issue` apprend si l'annulation avait été demandée à temps, ce que rend aussi
    /// cette fonction. Déjà finie (lâchée après [`Tache::finir`]), rien ne change.
    fn terminer(&self, issue: impl FnOnce(bool) -> Result<String, String>) -> bool {
        let Some((dernier, annulee)) = self.app.state::<Taches>().retirer(self.id) else {
            return false;
        };
        let (etape, detail) = conclure(issue(annulee), annulee);
        envoyer(
            &self.app,
            Avancement {
                progression: (etape == Etape::Finie).then_some(1.0),
                detail,
                etape,
                ..dernier
            },
        );
        montrer_dans_l_icone(&self.app);
        annulee
    }
}

impl Drop for Tache {
    fn drop(&mut self) {
        self.terminer(|_| laissee());
    }
}

/// Ce que montre la fin d'une tâche : réussie avec son bilan, annulée si on l'a demandé, sinon en échec avec sa raison.
fn conclure(issue: Result<String, String>, annulee: bool) -> (Etape, String) {
    match issue {
        Ok(bilan) => (Etape::Finie, bilan),
        Err(_) if annulee => (Etape::Annulee, "annulée".to_owned()),
        Err(raison) => (Etape::Echec, raison),
    }
}

/// L'issue d'une tâche lâchée sans [`Tache::finir`].
fn laissee() -> Result<String, String> {
    Err("interrompue avant la fin".to_owned())
}

/// Demande l'annulation d'une tâche ; le travail s'arrête à son prochain pas.
#[tauri::command(rename = "socle_annuler_tache")]
pub fn annuler_tache(taches: State<'_, Taches>, id: u64) -> bool {
    taches.annuler(id)
}

/// Les tâches en cours, la plus ancienne d'abord : une fenêtre qui s'ouvre apprend ainsi celles déjà lancées.
#[tauri::command(rename = "socle_lire_taches")]
pub fn lire_taches(taches: State<'_, Taches>) -> Vec<Avancement> {
    taches.liste()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annuler_leve_le_drapeau_de_cette_tache_seulement() {
        let taches = Taches::default();
        let (a, drapeau_a) = taches.inscrire("A");
        let (b, drapeau_b) = taches.inscrire("B");
        assert_ne!(a.id, b.id);
        assert!(taches.annuler(a.id));
        assert!(drapeau_a.load(Ordering::SeqCst));
        assert!(!drapeau_b.load(Ordering::SeqCst));
    }

    #[test]
    fn une_fenetre_qui_s_ouvre_lit_le_dernier_etat_des_taches_en_cours() {
        let taches = Taches::default();
        let avant = maintenant();
        let (a, _) = taches.inscrire("A");
        let (b, _) = taches.inscrire("B");
        assert!(a.debut >= avant && a.debut <= maintenant());
        let change = taches
            .changer(b.id, |avancement| {
                avancement.progression = Some(0.5);
                "fichier 3".clone_into(&mut avancement.detail);
                avancement.en_grand = true;
            })
            .unwrap();
        assert_eq!((change.id, change.debut), (b.id, b.debut));
        let liste = taches.liste();
        assert_eq!(liste.iter().map(|t| t.id).collect::<Vec<_>>(), [a.id, b.id]);
        assert!(!liste[0].en_grand);
        assert!(liste[1].en_grand);
        assert_eq!(
            (liste[1].progression, liste[1].detail.as_str()),
            (Some(0.5), "fichier 3")
        );
        // Finie, elle garde ce qu'on en savait, et plus rien ne la change.
        let (dernier, _) = taches.retirer(b.id).unwrap();
        assert!(dernier.en_grand);
        assert!(taches.changer(b.id, |_| ()).is_none());
        assert_eq!(taches.liste().len(), 1);
    }

    #[test]
    fn une_tache_qui_ne_sait_pas_s_arreter_refuse_l_annulation() {
        let taches = Taches::default();
        let (tache, drapeau) = taches.inscrire("A");
        assert!(
            tache.annulable,
            "une opération longue s'annule, sauf si l'appli dit le contraire"
        );
        taches.changer(tache.id, |avancement| avancement.annulable = false);
        assert!(!taches.annuler(tache.id));
        assert!(!drapeau.load(Ordering::SeqCst));
    }

    #[test]
    fn l_interface_recoit_les_noms_qu_elle_attend() {
        // Le double d'api.ts : un nom qui diffère arrive `undefined` dans la page, sans aucune erreur.
        let (avancement, _) = Taches::default().inscrire("A");
        let json = serde_json::to_value(avancement).unwrap();
        let mut noms: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
        noms.sort_unstable();
        assert_eq!(
            noms,
            [
                "annulable",
                "debut",
                "detail",
                "enGrand",
                "etape",
                "id",
                "lectureSeule",
                "libelle",
                "progression"
            ]
        );
        assert_eq!(json["etape"], "en-cours");
    }

    #[test]
    fn une_tache_lachee_en_route_est_interrompue_pas_reussie() {
        // Une erreur remontée par `?`, une panique : le travail n'est pas allé au bout, la barre ne se remplit pas.
        let (etape, detail) = conclure(laissee(), false);
        assert_eq!(etape, Etape::Echec);
        assert!(detail.contains("interrompue"), "{detail}");
        // L'utilisateur l'avait annulée : c'est ce qu'on lui dit.
        assert_eq!(conclure(laissee(), true), (Etape::Annulee, "annulée".to_owned()));
        assert_eq!(
            conclure(Ok("3 fichiers".to_owned()), false),
            (Etape::Finie, "3 fichiers".to_owned())
        );
    }

    #[test]
    fn une_annulation_demandee_avant_la_fin_compte() {
        let taches = Taches::default();
        let (annulee, _) = taches.inscrire("A");
        let (menee_au_bout, _) = taches.inscrire("B");
        assert!(taches.annuler(annulee.id));
        assert!(taches.retirer(annulee.id).unwrap().1);
        assert!(!taches.retirer(menee_au_bout.id).unwrap().1);
    }

    #[test]
    fn une_tache_finie_ou_inconnue_ne_s_annule_plus() {
        let taches = Taches::default();
        let (tache, drapeau) = taches.inscrire("A");
        taches.retirer(tache.id);
        assert!(!taches.annuler(tache.id));
        assert!(!drapeau.load(Ordering::SeqCst));
        assert!(!taches.annuler(999));
        assert!(taches.liste().is_empty());
        assert!(
            taches.retirer(tache.id).is_none(),
            "une seconde fin ne se montre pas"
        );
    }
}

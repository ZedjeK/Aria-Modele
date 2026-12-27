//! La fenêtre du socle : le lancement de l'appli (dossier de données, WebView2, proposition d'installation), la
//! fenêtre principale, l'icône de notification, les mises à jour et la désinstallation, et les commandes que
//! l'interface du socle appelle.
//!
//! L'appli n'écrit que son métier : elle donne son identité, son contexte Tauri et ses propres commandes à
//! [`lancer`], qui fait le reste.
//!
//! ```ignore
//! fn main() {
//!     aria_coeur::fenetre::lancer(
//!         IDENTITE,
//!         Appli::new(tauri::generate_context!(), tauri::generate_handler![commandes::mesurer_disque]),
//!     );
//! }
//! ```

mod avant_ecriture;
mod commandes;
pub mod demarrage_auto;
pub mod desinstallation;
#[cfg(feature = "droits")]
pub mod droits;
#[cfg(feature = "echanges")]
pub mod echanges;
pub mod erreur_fatale;
mod fermeture;
#[cfg(feature = "fichiers")]
pub mod fichiers;
pub mod icone;
pub mod installation;
mod instance;
#[cfg(feature = "liens")]
pub mod liens;
mod liste;
pub mod mise_a_jour;
#[cfg(feature = "notifications")]
pub mod notifications;
mod ouverture;
pub mod raccourci;
#[cfg(feature = "raccourcis")]
pub mod raccourcis;
mod suivi_mise_a_jour;
pub mod taches;
#[cfg(windows)]
mod touches;
mod veille;
#[cfg(windows)]
mod webview2;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use tauri::ipc::Invoke;
use tauri::window::Color;
use tauri::{
    AppHandle, Builder, Context, Emitter, LogicalSize, Manager, RunEvent, Theme, WebviewUrl,
    WebviewWindowBuilder, WindowEvent, Wry,
};

use crate::identite::{self, Identite};
use crate::installation::Lancement;
use crate::{Dossier, demarrage, journal, reprise};

pub use liste::COMMANDES;

/// L'étiquette de la fenêtre principale, citée par les capacités de l'appli et du socle.
pub const FENETRE: &str = "principale";

/// Ce que les commandes partagent. L'appli le lit dans ses propres commandes par `State<'_, Etat>`.
pub struct Etat {
    pub dossier: Dossier,
    /// Contrat : WebView2 range ses données dans le dossier de l'appli, jamais dans %LOCALAPPDATA%.
    pub cache_webview: PathBuf,
    /// Ce lancement propose l'installation : « Annuler » ne doit rien changer.
    pub installation_proposee: bool,
    /// Désinstallée, `programme\` reste à supprimer à la fermeture (voir `desinstallation::a_la_sortie`).
    pub desinstallee: AtomicBool,
    /// L'utilisateur a demandé d'effacer aussi ses données : fait à la fermeture, par la copie de fin.
    pub effacer_donnees: AtomicBool,
    /// Ce que l'ancienne version a laissé, déclaré par l'appli (`Appli::ancienne_version`).
    pub ancienne: Option<crate::ancienne_version::Restes>,
    /// Ce que l'appli veut dire avant de la ranger (`Appli::avertir_ancienne_version`).
    pub avertissement_ancienne: Option<String>,
    /// Les dossiers que l'effacement des données garde (`Appli::garder_a_l_effacement`).
    pub garder_a_l_effacement: &'static [(&'static str, &'static str)],
    /// Ce que l'appli range à elle dans son dossier de données (`Appli::contenu_des_donnees`).
    pub contenu_des_donnees: &'static [&'static str],
    /// L'interface de la fenêtre principale s'est montée (commande `interface_montee`) : sans elle, la fenêtre est
    /// vide, et la surveillance le dit.
    pub interface_montee: AtomicBool,
    /// La surveillance a dit la fenêtre vide : la fermer arrête alors l'appli, même celle qui sert en arrière-plan.
    pub fenetre_vide: AtomicBool,
    /// Les erreurs de l'interface déjà notées au journal pendant ce lancement (`erreur_interface`), bornées.
    pub erreurs_interface: AtomicU32,
}

/// Le gestionnaire des commandes de l'appli, tel que `tauri::generate_handler!` le rend.
type Commandes = Box<dyn Fn(Invoke<Wry>) -> bool + Send + Sync + 'static>;

/// Ce que l'appli ajoute au constructeur Tauri (son état, un greffon).
type Preparation = Box<dyn FnOnce(Builder<Wry>) -> Builder<Wry>>;

/// La reprise des données d'une ancienne version : l'ancien dossier, et ce qui en reprend les données.
type Reprise = (PathBuf, Box<dyn FnOnce(&Path, &Dossier, &mut reprise::Bilan)>);

/// Ce que l'appli apporte au socle : son contexte Tauri, ses commandes et, au besoin, ses ajouts au constructeur.
pub struct Appli {
    contexte: Context<Wry>,
    commandes: Commandes,
    preparation: Option<Preparation>,
    avant_ecriture: Option<avant_ecriture::Rappel>,
    reprise: Option<Reprise>,
    reprendre_sans: &'static [&'static str],
    menu_icone: &'static [icone::EntreeMenu],
    sur_menu: Option<icone::RappelMenu>,
    sur_ouverture: Option<ouverture::Rappel<AppHandle>>,
    ancienne: Option<crate::ancienne_version::Restes>,
    avertissement_ancienne: Option<String>,
    arguments_anciens: Vec<(&'static str, demarrage::ArgumentAncien)>,
    reprendre_demarrage: bool,
    fond_par_defaut: Option<(i64, i64)>,
    garder_a_l_effacement: &'static [(&'static str, &'static str)],
    contenu_des_donnees: &'static [&'static str],
    garder_selon: Option<crate::desinstallation::GardeSelon>,
    empechement: Option<mise_a_jour::Empechement>,
    suspension: Option<mise_a_jour::Suspension>,
    avant_de_quitter: Option<fermeture::Rappel<AppHandle>>,
    retraits: Vec<desinstallation::Retrait<AppHandle>>,
    demarrage_attendu: bool,
    reglages_prives: bool,
    titre_de_sauvegarde: Option<crate::sauvegardes::LireTitre>,
    #[cfg(feature = "fichiers")]
    types_fichiers: &'static [crate::fichiers::TypeFichier],
    #[cfg(feature = "fichiers")]
    fichiers_recents: bool,
    #[cfg(feature = "fichiers")]
    dossiers_recents: u32,
    #[cfg(feature = "raccourcis")]
    raccourcis: &'static [crate::raccourcis::RaccourciDeclare],
    #[cfg(feature = "raccourcis")]
    sur_raccourci: Option<raccourcis::Rappel>,
    #[cfg(feature = "liens")]
    liens: &'static [&'static str],
    #[cfg(feature = "droits")]
    operations_elevees: &'static [(&'static str, droits::Operation)],
    #[cfg(feature = "droits")]
    operations_permanentes: &'static [(&'static str, crate::canal::OperationPermanente)],
    #[cfg(feature = "droits")]
    a_l_arret_eleve: Option<fn()>,
    #[cfg(feature = "droits")]
    elevee: bool,
    #[cfg(feature = "droits")]
    dll_livrees: &'static [crate::droits::DllLivree],
    #[cfg(feature = "echanges")]
    echanges: (u16, &'static [crate::echanges::Echange]),
}

impl Appli {
    /// `contexte` : `tauri::generate_context!()` ; `commandes` : `tauri::generate_handler![...]` des seules
    /// commandes de l'appli. Elles s'autorisent dans son build.rs et ses capacités, comme avant.
    pub fn new(
        contexte: Context<Wry>,
        commandes: impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            contexte,
            commandes: Box::new(commandes),
            preparation: None,
            avant_ecriture: None,
            reprise: None,
            reprendre_sans: &[],
            menu_icone: &[],
            sur_menu: None,
            sur_ouverture: None,
            ancienne: None,
            avertissement_ancienne: None,
            arguments_anciens: Vec::new(),
            reprendre_demarrage: false,
            fond_par_defaut: None,
            garder_a_l_effacement: &[],
            contenu_des_donnees: &[],
            garder_selon: None,
            empechement: None,
            suspension: None,
            avant_de_quitter: None,
            retraits: Vec::new(),
            demarrage_attendu: false,
            reglages_prives: false,
            titre_de_sauvegarde: None,
            #[cfg(feature = "fichiers")]
            types_fichiers: &[],
            #[cfg(feature = "fichiers")]
            fichiers_recents: false,
            #[cfg(feature = "fichiers")]
            dossiers_recents: 0,
            #[cfg(feature = "raccourcis")]
            raccourcis: &[],
            #[cfg(feature = "raccourcis")]
            sur_raccourci: None,
            #[cfg(feature = "liens")]
            liens: &[],
            #[cfg(feature = "droits")]
            operations_elevees: &[],
            #[cfg(feature = "droits")]
            operations_permanentes: &[],
            #[cfg(feature = "droits")]
            a_l_arret_eleve: None,
            #[cfg(feature = "droits")]
            elevee: false,
            #[cfg(feature = "droits")]
            dll_livrees: &[],
            #[cfg(feature = "echanges")]
            echanges: (0, &[]),
        }
    }

    /// Ce que l'appli propose aux autres applis Aria (fonction `echanges`), sur `127.0.0.1:<port>` (son port de
    /// `docs/PORTS.md` ; un port libre s'il est pris). Une action passe par l'accord de l'utilisateur.
    #[cfg(feature = "echanges")]
    #[must_use]
    pub fn echanges(mut self, port: u16, echanges: &'static [crate::echanges::Echange]) -> Self {
        self.echanges = (port, echanges);
        self
    }

    /// Les opérations qui exigent les droits administrateur (fonction `droits`), chacune lancée seule par
    /// [`droits::executer_eleve`], avec l'accord de Windows. La fiche projet les nomme une par une.
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn operations_elevees(mut self, operations: &'static [(&'static str, droits::Operation)]) -> Self {
        self.operations_elevees = operations;
        self
    }

    /// Les opérations du processus élevé qui vit avec l'interface (décision 0018), demandées par
    /// [`droits::demander_eleve`]. Chacune doit rester sans danger quel que soit le demandeur : un programme qui
    /// s'injecte dans l'interface parle en son nom. `a_l_arret` est joué quand l'interface ferme ou disparaît.
    /// Réservé à une appli [`Appli::elevee_en_permanence`].
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn operations_permanentes(
        mut self,
        operations: &'static [(&'static str, crate::canal::OperationPermanente)],
        a_l_arret: Option<fn()>,
    ) -> Self {
        self.operations_permanentes = operations;
        self.a_l_arret_eleve = a_l_arret;
        self
    }
    /// Les sites dont l'appli ouvre des pages dans le navigateur (fonction `liens`) : des hôtes seuls
    /// (`"huggingface.co"`), en HTTPS, ceux que la fiche annonce dans « Connexions sortantes ». Un sous-domaine se
    /// déclare à part. Un hôte mal formé arrête le lancement avec son explication.
    #[cfg(feature = "liens")]
    #[must_use]
    pub fn liens(mut self, hotes: &'static [&'static str]) -> Self {
        self.liens = hotes;
        self
    }

    /// Les raccourcis clavier globaux de l'appli (fonction `raccourcis`) : modifiables et désactivables dans les
    /// Paramètres. Un appui envoie l'événement `raccourci` à la fenêtre et appelle [`Appli::sur_raccourci`].
    #[cfg(feature = "raccourcis")]
    #[must_use]
    pub fn raccourcis(mut self, raccourcis: &'static [crate::raccourcis::RaccourciDeclare]) -> Self {
        self.raccourcis = raccourcis;
        self
    }

    /// Ce que l'appli fait d'un raccourci, côté Rust (avec son identifiant), même fenêtre cachée.
    #[cfg(feature = "raccourcis")]
    #[must_use]
    pub fn sur_raccourci(mut self, rappel: impl Fn(&AppHandle, &str) + Send + Sync + 'static) -> Self {
        self.sur_raccourci = Some(std::sync::Arc::new(rappel));
        self
    }

    /// Les types de fichiers que l'appli sait ouvrir (fonction `fichiers`) : proposés dans les Paramètres, associés
    /// seulement si l'utilisateur coche la case, retirés à la désinstallation.
    #[cfg(feature = "fichiers")]
    #[must_use]
    pub fn types_de_fichiers(mut self, types: &'static [crate::fichiers::TypeFichier]) -> Self {
        self.types_fichiers = types;
        self
    }

    /// L'appli garde la liste des derniers fichiers ouverts (fonction `fichiers`) : `recents.json` du dossier de
    /// données, 20 par défaut, réglable dans les Paramètres (10, 20 ou 50). Elle y met un fichier après l'avoir ouvert
    /// (`noterRecent` dans l'interface, `fichiers::noter_fichier_recent` en Rust) ; le dialogue « Fichiers récents » du
    /// socle les liste et les rouvre. Sans cet appel, aucune liste n'est tenue.
    #[cfg(feature = "fichiers")]
    #[must_use]
    pub fn fichiers_recents(mut self) -> Self {
        self.fichiers_recents = true;
        self
    }

    /// L'appli garde aussi la liste des derniers dossiers ouverts (fonction `fichiers`), dans le même `recents.json` :
    /// `nombre` au plus, entre 1 et 100. Elle y met un dossier après l'avoir ouvert (`noterRecent(chemin, 'dossiers')`
    /// dans l'interface, `fichiers::noter_dossier_recent` en Rust). Sans cet appel, aucune liste n'est tenue ; les deux
    /// listes se déclarent chacune à part.
    #[cfg(feature = "fichiers")]
    #[must_use]
    pub fn dossiers_recents(mut self, nombre: u32) -> Self {
        self.dossiers_recents = nombre.clamp(1, crate::recents::MAXIMUM);
        self
    }

    /// Ajoute au constructeur Tauri ce que l'appli gère elle-même : son état (`.manage`), un greffon.
    ///
    /// Elle n'est pas jouée pendant la proposition d'installation, ni par `--quitter` : rien de l'appli ne démarre avant
    /// l'accord. Ni quand l'exe est relancé alors que l'appli est ouverte ; mais deux lancements au même instant la
    /// jouent tous les deux. Ce qui ne doit jamais se faire deux fois (ouvrir un port, rendre un réglage de Windows) va
    /// dans le `setup` d'un greffon : le second lancement s'arrête avant.
    #[must_use]
    pub fn preparer(mut self, preparation: impl FnOnce(Builder<Wry>) -> Builder<Wry> + 'static) -> Self {
        self.preparation = Some(Box::new(preparation));
        self
    }

    /// Convertit les données d'une ancienne version qui vivent dans le même dossier (son journal, ses réglages) avant
    /// que le socle y écrive : sinon il met de côté un journal qu'il ne sait pas lire, et repart de zéro.
    ///
    /// Joué une fois par lancement, juste avant la première écriture du socle, dossier de données prêt : quand l'appli
    /// s'ouvre, et quand l'utilisateur accepte l'installation. Jamais quand elle est seulement proposée, ni quand l'appli
    /// est déjà ouverte, ni par `--quitter`, une copie élevée ou la fin d'une désinstallation : un journal que le socle ne
    /// sait pas lire y reste tel quel. Il se rejoue à chaque lancement : il reconnaît ce qui est déjà converti, et n'y
    /// touche plus.
    ///
    /// Une erreur dit pourquoi, et veut dire que rien n'a changé. Le lancement ou l'installation s'arrête en la montrant,
    /// et le socle n'écrit rien.
    #[must_use]
    pub fn avant_ecriture(mut self, convertir: fn(&Dossier) -> Result<(), String>) -> Self {
        self.avant_ecriture = Some(convertir);
        self
    }

    /// Reprend une fois les données d'une ancienne version de l'appli, rangées dans `ancien` (voir
    /// [`reprise::une_fois`]) : au premier lancement de l'appli installée, avant sa fenêtre. Coupée en route, elle n'est
    /// pas recommencée : une boîte le dit, et la copie de l'ancien dossier reste.
    #[must_use]
    pub fn reprendre(
        mut self,
        ancien: impl Into<PathBuf>,
        reprendre: impl FnOnce(&Path, &Dossier, &mut reprise::Bilan) + 'static,
    ) -> Self {
        self.reprise = Some((ancien.into(), Box::new(reprendre)));
        self
    }

    /// Ce que la reprise laisse sur place, par son nom à la racine de l'ancien dossier (`modeles`, `moteurs`) : la copie
    /// le doublerait, et un seul fichier verrouillé dedans reporterait toute la reprise. Le bilan et le journal nomment
    /// chaque élément laissé (voir [`reprise::une_fois_sans`]). Un nom refusé ([`reprise::verifier_laisses`]) arrête le
    /// lancement. Sans effet sans [`Appli::reprendre`].
    #[must_use]
    pub fn reprendre_sans(mut self, noms: &'static [&'static str]) -> Self {
        self.reprendre_sans = noms;
        self
    }

    /// Les lignes propres à l'appli dans le menu de l'icône (appli en arrière-plan) : « Agir sans ouvrir »
    /// ([`icone::EntreeMenu::agir`], fait par [`Appli::sur_menu`]) et « Aller à » ([`icone::EntreeMenu::aller_a`],
    /// une page de l'interface). [`icone::activer_entree`] grise une ligne tant qu'elle n'est pas possible.
    #[must_use]
    pub fn menu_icone(mut self, entrees: &'static [icone::EntreeMenu]) -> Self {
        self.menu_icone = entrees;
        self
    }

    /// Ce que l'appli fait d'une ligne « Agir sans ouvrir », côté Rust (avec son identifiant), fenêtre cachée ou
    /// non.
    #[must_use]
    pub fn sur_menu(mut self, rappel: impl Fn(&AppHandle, &str) + Send + Sync + 'static) -> Self {
        self.sur_menu = Some(std::sync::Arc::new(rappel));
        self
    }

    /// Appelé chaque fois que la fenêtre principale s'ouvre : au lancement (sauf `--silencieux`), puis quand l'icône, un
    /// second lancement ou une notification la ramène, même si elle était déjà là, derrière une autre. Jamais pendant
    /// la proposition d'installation, ni quand l'utilisateur rend sa taille à une fenêtre réduite, depuis la barre des
    /// tâches. Pour retirer de l'icône une alerte que la fenêtre montre, par exemple :
    /// `icone::changer(app, |etat| etat.attention = None)`.
    ///
    /// Hors du fil de l'interface, sur un fil à part à chaque ouverture : un rappel lent ne retient pas la fenêtre, et
    /// deux appels peuvent se chevaucher. S'il ramène lui-même la fenêtre, il n'est pas rappelé.
    #[must_use]
    pub fn sur_ouverture(mut self, rappel: impl Fn(&AppHandle) + Send + Sync + 'static) -> Self {
        self.sur_ouverture = Some(std::sync::Arc::new(rappel));
        self
    }

    /// Ce que l'ancienne version a laissé (son exe, ses fichiers, ses dossiers ailleurs, ses entrées de démarrage
    /// sous un autre nom), à déclarer avec [`Appli::reprendre`] : une fois la reprise faite, les Paramètres
    /// proposent de le ranger dans `sauvegardes\ancienne-version-<date>\` (voir [`crate::ancienne_version`]).
    #[must_use]
    pub fn ancienne_version(mut self, restes: crate::ancienne_version::Restes) -> Self {
        self.ancienne = Some(restes);
        self
    }

    /// Une phrase de l'appli, montrée avant de ranger l'ancienne version : ce que le socle ne peut pas savoir
    /// (« L'ancienne version ne se lancera plus. »). Sans effet sans [`Appli::ancienne_version`].
    #[must_use]
    pub fn avertir_ancienne_version(mut self, phrase: impl Into<String>) -> Self {
        self.avertissement_ancienne = Some(phrase.into());
        self
    }

    /// Dit ce que devient un argument d'une version d'avant le socle : ses tâches planifiées le donnent encore à l'exe,
    /// et une fenêtre s'ouvrirait à chaque ouverture de session. À répéter pour chaque argument, écrit avec son tiret ;
    /// les majuscules ne comptent pas. Un nom vide, sans tiret ou réservé au socle empêche le lancement.
    #[must_use]
    pub fn argument_ancien(mut self, nom: &'static str, effet: demarrage::ArgumentAncien) -> Self {
        self.arguments_anciens.push((nom, effet));
        self
    }

    /// Ranger l'ancienne version garde le démarrage avec Windows qu'elle avait, au lieu de le retirer, quand son entrée
    /// lance déjà l'exe installé sous un autre nom (« Aria Studio » pour « Aria-Studio ») : l'entrée passe au nom de
    /// l'appli, activée ou désactivée comme elle l'était (voir [`crate::ancienne_version::ranger_en_reprenant`]).
    ///
    /// L'entrée se déclare dans [`Appli::ancienne_version`]. Sans effet pour une appli qui n'est pas en arrière-plan,
    /// ou élevée en permanence : l'entrée est alors retirée. Une phrase d'[`Appli::avertir_ancienne_version`] qui
    /// annonce ce retrait devient fausse, et se change en même temps.
    #[must_use]
    pub fn reprendre_demarrage(mut self) -> Self {
        self.reprendre_demarrage = true;
        self
    }

    /// L'appli rend un service qui doit reprendre à l'ouverture de session (un coffre que joignent les téléphones) :
    /// tant que « Démarrer avec Windows » est décoché, son icône le signale en orange, « ne démarrera pas avec
    /// Windows », dans l'infobulle et le bloc « État » du menu. Sans effet pour une appli qui ne sert pas en
    /// arrière-plan. Sans cet appel, rien n'est signalé : le démarrage avec Windows reste un simple choix.
    #[must_use]
    pub fn demarrage_attendu(mut self) -> Self {
        self.demarrage_attendu = true;
        self
    }

    /// Les réglages propres de l'appli (clé `appli`) sont privés : le diagnostic et le journal n'en donnent que les
    /// noms, et le diagnostic masque aussi les lignes plus anciennes du journal qui en citent les valeurs. Sans cet
    /// appel, les valeurs sont recopiées.
    #[must_use]
    pub fn diagnostic_sans_reglages_propres(mut self) -> Self {
        self.reglages_prives = true;
        self
    }

    /// Donne un titre aux sauvegardes de la page « Journal », pour des fichiers dont le nom ne dit rien (une
    /// conversation gardée sous un numéro). `lire` reçoit le fichier d'où vient la copie, puis le contenu de la copie, et
    /// rend son titre ; `None` pour un fichier qu'il ne connaît pas. Les copies déjà faites en ont un aussi. Appelée hors
    /// du fil de la fenêtre, à chaque ouverture de la page, pour les copies de 8 Mo au plus. Sans cet appel, la page ne
    /// montre que le nom des copies.
    #[must_use]
    pub fn titre_de_sauvegarde(mut self, lire: crate::sauvegardes::LireTitre) -> Self {
        self.titre_de_sauvegarde = Some(lire);
        self
    }

    /// Le nombre d'éléments du fond animé par passage, au premier lancement (la fiche le dit) : de `minimum` à
    /// `maximum`, entre 1 et 12. L'utilisateur le change ensuite dans les Paramètres ; ses réglages enregistrés ne
    /// bougent pas. Sans cet appel, de 2 à 5.
    #[must_use]
    pub fn fond_par_defaut(mut self, minimum: i64, maximum: i64) -> Self {
        self.fond_par_defaut = Some((minimum, maximum));
        self
    }

    /// L'appli a besoin des droits administrateur en permanence (décisions 0017 et 0018). Son programme, ses mises à
    /// jour et la version gardée vont alors dans `Program Files\Aria-<Nom>`, que seuls les administrateurs modifient.
    /// Son interface tourne sans droits ; ce qui les exige est fait par le processus élevé
    /// ([`Appli::operations_permanentes`]). Elle ne se lance pas si ce dossier est modifiable sans droits, ni si
    /// `main` ne commence pas par [`proteger_lancement`].
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn elevee_en_permanence(mut self) -> Self {
        self.elevee = true;
        self
    }

    /// Les bibliothèques que l'appli livre à côté de son exe et charge elle-même par
    /// [`charger_dll_livree`](crate::droits::charger_dll_livree) (décision 0020) : nom et SHA-256 exacts. La garde
    /// d'élévation les accepte, elles seules. Réservé à une appli [`Appli::elevee_en_permanence`] : le lancement
    /// échoue sinon.
    #[cfg(feature = "droits")]
    #[must_use]
    pub fn dll_livrees(mut self, dll: &'static [crate::droits::DllLivree]) -> Self {
        self.dll_livrees = dll;
        self
    }

    /// Les dossiers du dossier de données que « Supprimer aussi mes données » garde à la désinstallation, avec ce
    /// qu'ils contiennent, pour le dialogue (`("models", "les modèles de la version 0.27, 26 Go")`) : une ancienne
    /// version reprise sur place, des fichiers lourds partagés. Des noms seuls, à la racine ; ni `cache` ni
    /// `programme`. Sans cet appel, tout le dossier s'efface.
    #[must_use]
    pub fn garder_a_l_effacement(mut self, gardes: &'static [(&'static str, &'static str)]) -> Self {
        self.garder_a_l_effacement = gardes;
        self
    }

    /// Ce que l'appli range à elle dans son dossier de données, en plus de ce que le socle y met, dans les mots de
    /// l'utilisateur (`&["campagnes", "personnages"]`) : le dialogue « Désinstaller » le nomme avant « réglages,
    /// journal, sauvegardes et secrets », pour que « Supprimer aussi mes données » dise ce qui part. Sans cet appel, il ne
    /// cite que ces quatre-là.
    #[must_use]
    pub fn contenu_des_donnees(mut self, contenu: &'static [&'static str]) -> Self {
        self.contenu_des_donnees = contenu;
        self
    }

    /// Des dossiers à garder que l'appli calcule d'après ce qu'elle contient (un dossier de modèles choisi dans ses
    /// réglages) : leur nom à la racine du dossier de données et ce qu'ils contiennent. Ils s'ajoutent à ceux de
    /// [`Appli::garder_a_l_effacement`]. La fonction est relue à l'ouverture du dialogue, à la désinstallation et au
    /// moment d'effacer. Une erreur dit pourquoi rien ne doit être effacé : le dialogue la montre, et la case reste
    /// décochée.
    #[must_use]
    pub fn garder_selon(mut self, selon: crate::desinstallation::GardeSelon) -> Self {
        self.garder_selon = Some(selon);
        self
    }

    /// Retire, à la désinstallation, ce que l'appli a posé hors de son dossier et que le socle ne connaît pas (règle
    /// du pare-feu, tâche planifiée, clé du registre, certificat). `etape` est annoncée dans le dialogue, puis
    /// `retirer` donne ce qu'il a fait (« retiré », « rien à retirer ») ou pourquoi il ne l'a pas fait : une ligne du
    /// bilan et du journal. Un appel par étape, jouées dans l'ordre, l'une après l'autre même si une échoue. `retirer`
    /// ne défait que ce que l'appli a posé elle-même, supporte d'être rejoué, et tourne sur un fil à part : il peut
    /// demander une opération élevée (fonction `droits`).
    #[must_use]
    pub fn a_la_desinstallation(
        mut self,
        etape: &'static str,
        retirer: impl Fn(&AppHandle) -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        self.retraits.push((etape, Box::new(retirer)));
        self
    }

    /// Empêche la mise à jour intégrée tant que l'appli est occupée (une partie, un calcul, un banc d'essai).
    /// `occupee` rend `Some(raison)` quand la mise à jour doit attendre, `None` sinon ; le dialogue de mise à jour
    /// montre « mise à jour impossible pour l'instant : » suivi de la raison, telle quelle. Elle est demandée avant
    /// le téléchargement, puis de nouveau juste avant de remplacer l'exe. Sans elle, la mise à jour s'installe dès
    /// que l'utilisateur la demande.
    #[must_use]
    pub fn empecher_mise_a_jour(
        mut self,
        occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.empechement = Some(Box::new(occupee));
        self
    }

    /// Ferme la file de l'appli pendant qu'elle se met à jour. `suspendre` est appelée juste avant de remplacer l'exe,
    /// après la dernière question d'[`Appli::empecher_mise_a_jour`], et ce qu'elle rend vit jusqu'à l'arrêt : sans elle,
    /// un travail peut démarrer entre cette question et la relance, et se perdre. Si la mise à jour échoue ou s'annule, ce
    /// qu'elle a rendu disparaît (`Drop`), et l'appli reprend. `Err(raison)` refuse la mise à jour, comme
    /// `empecher_mise_a_jour`.
    #[must_use]
    pub fn pendant_mise_a_jour<R: Send + 'static>(
        mut self,
        suspendre: impl Fn(&AppHandle) -> Result<R, String> + Send + Sync + 'static,
    ) -> Self {
        self.suspension = Some(Box::new(move |app| {
            suspendre(app).map(|retenue| Box::new(retenue) as mise_a_jour::Retenue)
        }));
        self
    }

    /// Appelé une fois, juste avant que l'appli s'arrête : elle y remet en place ce qu'elle a changé ailleurs (un réglage
    /// de la carte graphique, des ventilateurs) et arrête ce qu'elle a lancé. « Quitter », `--quitter`, la croix d'une
    /// appli sans arrière-plan, une mise à jour (avant de lancer la nouvelle version), la désinstallation et la fin de la
    /// session de Windows y passent. Jamais pendant la proposition d'installation, ni quand la croix range l'appli dans
    /// son icône.
    ///
    /// Il a quatre secondes : au-delà, l'appli s'arrête quand même, et le journal le dit. Il tourne hors du fil de
    /// l'interface, qui l'attend : il ne touche pas à la fenêtre, et n'attend rien qui y touche. Attendre un fil qui finit
    /// sa tâche ([`taches::Tache`]) ou change l'icône ([`icone::changer`]) ne bloque pas. Il supporte d'être rejoué, si la
    /// relance qui suit une mise à jour échoue.
    ///
    /// Un plantage, un arrêt forcé ou une coupure de courant ne le jouent pas : ce qui doit être remis en place l'est
    /// aussi au lancement suivant (voir `reglages_windows` pour un réglage de Windows).
    #[must_use]
    pub fn avant_de_quitter(mut self, rappel: impl Fn(&AppHandle) + Send + Sync + 'static) -> Self {
        self.avant_de_quitter = Some(std::sync::Arc::new(rappel));
        self
    }
}

/// Lance l'appli et ne rend la main qu'à sa fermeture. Une erreur de démarrage est montrée dans une boîte de
/// dialogue de Windows, et l'exe s'arrête avec le code 1. C'en est une si le socle a servi avant de connaître
/// l'identité de l'appli : `main` appelle alors [`identite::definir`] en première ligne, puis lance avec la même.
pub fn lancer(identite: Identite, appli: Appli) {
    // Avant tout enregistrement, reprise et préparation de l'appli comprises.
    if appli.reglages_prives {
        crate::reglages::declarer_prives();
    }
    let resultat = identite::definir(identite)
        .and_then(|()| identite::verifier_definie_d_abord())
        .and_then(|()| demarrer(appli));
    if let Err(message) = resultat {
        erreur_fatale::afficher(&message);
        std::process::exit(1);
    }
}

/// Une appli élevée ne prend pas ses réglages de WebView2 dans l'environnement : un programme sans droits peut y
/// poser un autre moteur d'affichage ou des options, qui tourneraient alors avec les droits administrateur.
#[cfg(feature = "droits")]
#[allow(unsafe_code)]
fn oublier_reglages_webview2() {
    for (nom, _) in std::env::vars_os() {
        if nom_de_webview2(&nom.to_string_lossy()) {
            // SAFETY : sous Windows, l'environnement se lit et s'écrit sans risque entre fils ; l'appel a lieu avant
            // la fenêtre.
            unsafe { std::env::remove_var(&nom) };
        }
    }
}

#[cfg(all(windows, feature = "droits"))]
fn refuser_les_redirections() -> std::io::Result<()> {
    crate::reserve::windows::refuser_les_redirections()
}

#[cfg(all(not(windows), feature = "droits"))]
fn refuser_les_redirections() -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(windows, feature = "droits"))]
fn charger_depuis_windows() -> std::io::Result<()> {
    crate::reserve::windows::charger_depuis_windows()
}

#[cfg(all(not(windows), feature = "droits"))]
fn charger_depuis_windows() -> std::io::Result<()> {
    Ok(())
}

/// Ce qu'a donné [`proteger_lancement`] ; rien si l'appli ne l'a pas appelée.
#[cfg(feature = "droits")]
static LANCEMENT_PROTEGE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();

/// Les bibliothèques de Windows se chargent depuis `System32`, jamais du dossier de l'exe. Pour une appli élevée en
/// permanence : la toute première ligne de `main`, avant `tauri::generate_context!()`, qui charge déjà l'icône de
/// l'exe. Sans elle, [`lancer`] refuse de démarrer.
#[cfg(feature = "droits")]
pub fn proteger_lancement() {
    LANCEMENT_PROTEGE.get_or_init(|| {
        charger_depuis_windows()
            .map_err(|e| format!("Windows n'a pas protégé le chargement de ses bibliothèques : {e}"))
    });
}

#[cfg(feature = "droits")]
fn lancement_protege(fait: Option<&Result<(), String>>) -> Result<(), String> {
    fait.cloned().unwrap_or_else(|| {
        Err(
            "une appli élevée en permanence commence par « fenetre::proteger_lancement() », en première ligne de \
             main (décision 0017)"
                .to_owned(),
        )
    })
}

/// Les bibliothèques livrées : pour une appli élevée en permanence seulement. Ailleurs, l'exe est dans un dossier du
/// profil, où une bibliothèque se remplacerait entre son contrôle et son chargement (décision 0020).
#[cfg(feature = "droits")]
fn retenir_les_dll(declarees: &'static [crate::droits::DllLivree], elevee: bool) -> Result<(), String> {
    if !declarees.is_empty() && !elevee {
        return Err(
            "des bibliothèques livrées (Appli::dll_livrees) demandent une appli élevée en permanence (décision 0020)"
                .to_owned(),
        );
    }
    crate::droits::verifier_declarations(declarees)?;
    crate::droits::retenir_dll(declarees);
    Ok(())
}

#[cfg(feature = "droits")]
fn nom_de_webview2(nom: &str) -> bool {
    nom.to_ascii_uppercase().starts_with("WEBVIEW2_")
}

/// Le dossier d'une appli élevée : son programme dans `Program Files\Aria-<Nom>`.
#[cfg(all(windows, feature = "droits"))]
fn reserver(dossier: Dossier) -> Result<Dossier, String> {
    let programmes = crate::reserve::windows::programmes()
        .map_err(|e| format!("le dossier des programmes de Windows est introuvable : {e}"))?;
    // Le nom de l'exe, sans extension : « Aria-Nom ».
    Ok(dossier.avec_programme_reserve(programmes.join(identite::nom_exe())))
}

#[cfg(all(not(windows), feature = "droits"))]
fn reserver(dossier: Dossier) -> Result<Dossier, String> {
    Ok(dossier)
}

/// Contrôle du lancement d'une appli élevée (décision 0017) : le dossier et chaque fichier livré ne sont modifiables
/// que par les administrateurs. Rien à dire pour une autre appli.
#[cfg(all(windows, feature = "droits"))]
pub(crate) fn non_reservee(dossier: &Dossier) -> Option<String> {
    let programme = dossier.reserve()?;
    let livres = crate::installation::lire_liste(programme)
        .ok()
        .flatten()
        .unwrap_or_else(|| vec![crate::installation::nom_exe()]);
    // Avant la première installation, aucun de ces fichiers n'existe : le dossier seul se juge. Toute autre erreur
    // de lecture reste un refus.
    let presents = livres.iter().map(|nom| programme.join(nom)).filter(
        |c| !matches!(std::fs::symlink_metadata(c), Err(e) if e.kind() == std::io::ErrorKind::NotFound),
    );
    std::iter::once(programme.to_path_buf())
        .chain(presents)
        .find_map(
            |chemin| match crate::reserve::windows::pourquoi_non_reserve(&chemin) {
                Ok(raison) => raison,
                Err(e) => Some(format!("« {} » : droits illisibles ({e})", chemin.display())),
            },
        )
        .map(|raison| {
            format!("l'appli ne se lance pas : un programme sans droits pourrait la remplacer. {raison}")
        })
}

#[cfg(not(all(windows, feature = "droits")))]
pub(crate) fn non_reservee(_dossier: &Dossier) -> Option<String> {
    None
}

/// L'exe en cours est-il celui du programme installé ?
#[cfg(feature = "droits")]
fn installe_ici(dossier: &Dossier) -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        crate::installation::place_de(&exe, &dossier.programme()) == crate::installation::Place::Installee
    })
}
fn demarrer(appli: Appli) -> Result<(), String> {
    let noms_gardes: Vec<&str> = appli.garder_a_l_effacement.iter().map(|(nom, _)| *nom).collect();
    crate::desinstallation::verifier_gardes(&noms_gardes)?;
    crate::desinstallation::verifier_contenu(appli.contenu_des_donnees)?;
    reprise::verifier_laisses(appli.reprendre_sans)?;
    demarrage::verifier_les_anciens(&appli.arguments_anciens)?;
    // Avant toute lecture des arguments : ceux d'une version d'avant le socle sont traduits, ou arrêtent ce lancement.
    let Some(arguments) = demarrage::traduire_les_anciens(
        demarrage::arguments_en_texte(std::env::args_os()),
        &appli.arguments_anciens,
    ) else {
        return Ok(());
    };
    // Avant toute lecture des réglages : des réglages neufs prennent le fond choisi par l'appli.
    // Avant la copie de fin, qui efface : elle relit le calcul de l'appli comme la fenêtre.
    if let Some(selon) = appli.garder_selon {
        crate::desinstallation::definir_garde_selon(selon);
    }
    if let Some((minimum, maximum)) = appli.fond_par_defaut {
        crate::reglages::definir_fond_par_defaut(minimum, maximum)?;
    }
    let dossier = Dossier::du_profil().map_err(|e| e.to_string())?;
    #[cfg(feature = "droits")]
    let mut sans_protection = None;
    #[cfg(feature = "droits")]
    // En développement (compilé avec les assertions de débogage), une appli élevée tourne sans droits, comme les
    // autres : elle n'a ni manifeste ni dossier réservé.
    let dossier = if appli.elevee && !cfg!(debug_assertions) {
        lancement_protege(LANCEMENT_PROTEGE.get())?;
        // L'interface tourne sans droits (décision 0018), mais elle parle au processus élevé : son moteur d'affichage
        // ne se choisit pas dans l'environnement.
        oublier_reglages_webview2();
        // Avec les droits (processus élevé, copie élevée) : avant toute écriture dans le dossier de données.
        if installation::est_eleve() {
            sans_protection = refuser_les_redirections().err();
        }
        reserver(dossier)?
    } else {
        dossier
    };
    // Copie de l'exe qui finit une désinstallation : ni fenêtre ni Tauri ; elle vide programme\ et s'arrête.
    if let Some(processus) = crate::desinstallation::processus_a_attendre(&arguments) {
        let effacer = crate::desinstallation::effacer_demande(&arguments);
        desinstallation::finir(&dossier, processus, effacer, appli.garder_a_l_effacement);
        return Ok(());
    }
    // Second lancement d'une proposition d'installation refusée : ni fenêtre ni Tauri ; il retire le profil de WebView2
    // une fois l'appli fermée, et s'arrête.
    if let Some(processus) = crate::installation::retrait_demande(&arguments) {
        installation::retirer_apres_la_fin_de_l_appli(&dossier, processus);
        return Ok(());
    }
    // Copie élevée pour une seule opération : ni fenêtre, ni Tauri, ni journal ; elle répond et s'arrête.
    #[cfg(feature = "droits")]
    {
        retenir_les_dll(appli.dll_livrees, appli.elevee)?;
        droits::retenir_permanentes(!appli.operations_permanentes.is_empty());
        // Le processus élevé qui vit avec l'interface : ni fenêtre, ni Tauri, ni journal.
        if let Some(demande) = crate::canal::processus_demande(&arguments) {
            // Hors développement, seul l'exe d'un dossier que les administrateurs modifient travaille élevé.
            // Et c'est cet exe-ci qui doit y être : lancé du zip ou du profil, il ne travaille pas.
            let reserve = appli.elevee && non_reservee(&dossier).is_none() && installe_ici(&dossier);
            let code = match demande {
                Ok(sid) if reserve || cfg!(debug_assertions) => {
                    // Les fichiers « .ancien » de `Program Files` ne se retirent qu'avec les droits.
                    if reserve {
                        crate::installation::nettoyer(&dossier.programme());
                    }
                    droits::executer_processus_eleve(
                        &sid,
                        appli.operations_permanentes,
                        appli.a_l_arret_eleve,
                    )
                }
                _ => 2,
            };
            std::process::exit(code);
        }
        droits::retenir(appli.operations_elevees);
        if let Some(lancement) = crate::droits::lancement(&arguments, identite::dossier_donnees()) {
            // La copie lit et écrit dans le profil : Windows n'y suit plus les jonctions posées sans droits. Si ce
            // Windows ne sait pas le faire, le contrôle de `executer_dans_la_copie` reste.
            let _ = refuser_les_redirections();
            std::process::exit(droits::executer_dans_la_copie(lancement));
        }
        droits::prendre_empreinte();
    }
    // L'appli convertit elle-même les données d'une ancienne version : d'ici là, rien ne remplace son journal, pas même
    // la note d'une panique.
    let avant_ecriture = avant_ecriture::AvantEcriture::new(appli.avant_ecriture, &dossier);
    // Une panique est notée au journal ; dans l'exe (`panic = "abort"`), une boîte de Windows la dit avant l'arrêt,
    // au lieu d'une fermeture sans un mot.
    crate::plantage::noter(dossier.clone(), |ligne| {
        if cfg!(panic = "abort") {
            erreur_fatale::plantage(ligne);
        }
    });
    // Avant le greffon d'instance unique, qui y lit le nom de son verrou.
    let identifiant = instance::identifiant(&appli.contexte.config().identifier, &dossier);
    // Relancé alors que l'appli est ouverte : le greffon lui rend la main pendant `build`, plus bas. D'ici là, rien ne se
    // range, ne s'écrit ni ne démarre une seconde fois. Gardé jusqu'à la fin : voir `deja_ouverte`.
    let appli_ouverte = instance::deja_ouverte(&identifiant);
    if appli_ouverte.is_none() {
        // Restes d'un remplacement précédent, maintenant que l'ancienne version est arrêtée.
        crate::installation::nettoyer(&dossier.programme());
        // La copie qui a fini une désinstallation précédente, si elle n'a pas pu partir d'elle-même.
        crate::desinstallation::nettoyer_aide(&dossier.cache());
    }
    // Sans WebView2, la fenêtre ne peut pas s'afficher : l'appli le dit et propose la page de Microsoft.
    if !webview2_present() {
        journal::consigner(&dossier, "lancement", WEBVIEW2_ABSENT);
        erreur_fatale::webview2_absent();
        std::process::exit(1);
    }
    // Lancé à l'ouverture de session : l'icône seule, la fenêtre reste rangée jusqu'à ce qu'on l'ouvre.
    let silencieux = identite::en_fond() && demarrage::est_silencieux(&arguments);
    // `--quitter` : l'instance unique transmet la demande à l'appli ouverte ; sans elle, ce lancement s'arrête dans
    // `setup`, sans fenêtre, sans installation ni reprise.
    let quitter = demarrage::quitter_demande(&arguments);
    // D'où vient l'exe (décision 0008) : installée, zip décompressé à installer, aperçu du zip, ou compilé à la main.
    let exe = std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))?;
    let temporaire = std::env::temp_dir();
    let lancement = crate::installation::lancement(&exe, &dossier, Some(&temporaire));
    let proposer = match lancement {
        Lancement::ADecompresser => {
            journal::consigner(&dossier, "lancement", DEPUIS_L_APERCU);
            // La boîte attend un clic : le verrou gardé jusque-là empêcherait l'appli, fermée entre-temps, de se rouvrir.
            drop(appli_ouverte);
            erreur_fatale::decompresser_d_abord();
            return Ok(());
        }
        Lancement::AInstaller => !silencieux && !quitter,
        Lancement::Installee if quitter => false,
        Lancement::Installee => {
            if let Some(raison) = non_reservee(&dossier) {
                journal::consigner(&dossier, "lancement", &raison);
                return Err(raison);
            }
            false
        }
        Lancement::Developpement => false,
    };
    // Ce lancement ouvre-t-il l'appli ? Sinon, rien de l'appli ne s'écrit ni ne démarre.
    let ouvre_l_appli = !proposer && !quitter && appli_ouverte.is_none();
    // Pendant la proposition d'installation, le dossier de données n'est pas créé : « Annuler » ne doit rien y laisser.
    // L'installation et le lancement qui suit le préparent.
    if !proposer {
        dossier.preparer().map_err(|e| e.to_string())?;
    }
    // Pendant la proposition d'installation, rien ne s'écrit au journal : « Annuler » ne doit rien changer, et celui
    // d'une ancienne version peut être d'un autre format.
    if ouvre_l_appli {
        avant_ecriture.jouer(&dossier)?;
        if lancement == Lancement::Installee {
            // « Démarrer avec Windows » coché depuis le zip, ou par l'ancienne version : Windows lancerait l'autre exe.
            demarrage_auto::suivre(&dossier, &exe);
        }
        journal::consigner(
            &dossier,
            "lancement",
            &format!(
                "{} {} (socle {})",
                identite::nom(),
                identite::version(),
                identite::VERSION_SOCLE
            ),
        );
        #[cfg(feature = "droits")]
        if let Some(e) = sans_protection {
            journal::consigner(
                &dossier,
                "lancement",
                &format!("ce Windows ne sait pas refuser les jonctions posées sans droits : {e}"),
            );
        }
    }
    let cache_webview = dossier.cache_webview();
    let Appli {
        mut contexte,
        commandes,
        preparation,
        avant_ecriture: _,
        reprise: a_reprendre,
        reprendre_sans,
        menu_icone,
        sur_menu,
        sur_ouverture,
        ancienne,
        avertissement_ancienne,
        arguments_anciens,
        reprendre_demarrage,
        fond_par_defaut: _,
        garder_a_l_effacement,
        contenu_des_donnees,
        garder_selon: _,
        empechement,
        suspension,
        avant_de_quitter,
        retraits,
        demarrage_attendu,
        reglages_prives,
        titre_de_sauvegarde,
        #[cfg(feature = "droits")]
            dll_livrees: _,
        #[cfg(feature = "fichiers")]
        types_fichiers,
        #[cfg(feature = "fichiers")]
        fichiers_recents,
        #[cfg(feature = "fichiers")]
        dossiers_recents,
        #[cfg(feature = "raccourcis")]
            raccourcis: raccourcis_declares,
        #[cfg(feature = "raccourcis")]
        sur_raccourci,
        #[cfg(feature = "liens")]
            liens: hotes_liens,
        #[cfg(feature = "droits")]
            operations_elevees: _,
        #[cfg(feature = "droits")]
            operations_permanentes: _,
        #[cfg(feature = "droits")]
            a_l_arret_eleve: _,
        #[cfg(feature = "droits")]
            elevee: _,
        #[cfg(feature = "echanges")]
            echanges: (port_echanges, echanges_proposes),
    } = appli;
    // Une ligne du menu de l'icône mal déclarée se voit dès le premier lancement, pas au premier clic.
    icone::verifier_entrees(menu_icone)?;
    desinstallation::verifier_retraits(&retraits)?;
    #[cfg(feature = "liens")]
    crate::liens::verifier_hotes(hotes_liens)?;
    contexte.config_mut().identifier = identifiant;
    let mut constructeur = Builder::default()
        // Toujours le premier greffon : relancer l'exe ramène la fenêtre existante au lieu d'en ouvrir une autre.
        // Un second lancement silencieux (ouverture de session) ne fait pas surgir la fenêtre.
        .plugin(tauri_plugin_single_instance::init(move |app, arguments, dossier_courant| {
            // Le second lancement transmet ses arguments tels quels.
            let Some(arguments) = demarrage::traduire_les_anciens(arguments, &arguments_anciens) else {
                return;
            };
            // `--quitter` : l'appli se ferme comme par « Quitter ».
            if demarrage::quitter_demande(arguments.iter().skip(1)) {
                let etat = app.state::<Etat>();
                if !etat.installation_proposee {
                    journal::consigner(&etat.dossier, "arrêt", "fermeture demandée par --quitter");
                }
                app.exit(0);
                return;
            }
            // L'exe d'un zip décompressé, lancé pendant que l'appli tourne : il ne peut pas proposer de s'installer. Le dire,
            // au lieu de ramener la fenêtre sans un mot, comme si rien ne s'était passé.
            let etat = app.state::<Etat>();
            if !etat.installation_proposee
                && crate::installation::propose_de_s_installer(
                    &arguments,
                    &dossier_courant,
                    &etat.dossier,
                    Some(&std::env::temp_dir()),
                )
            {
                journal::consigner(
                    &etat.dossier,
                    "lancement",
                    "une version à installer a été lancée pendant que l'appli est ouverte : à quitter d'abord",
                );
                ramener(app);
                // Sur un fil à part : la boîte attend un clic, et ce rappel ne doit pas bloquer l'appli.
                std::thread::spawn(|| erreur_fatale::avertir(&erreur_fatale::texte_a_quitter()));
                return;
            }
            if !demarrage::est_silencieux(arguments.iter().skip(1)) {
                ramener(app);
            }
            #[cfg(feature = "fichiers")]
            fichiers::a_la_relance(app, &arguments);
        }))
        .manage(Etat {
            dossier,
            cache_webview,
            installation_proposee: proposer,
            desinstallee: AtomicBool::new(false),
            effacer_donnees: AtomicBool::new(false),
            ancienne,
            avertissement_ancienne,
            garder_a_l_effacement,
            contenu_des_donnees,
            interface_montee: AtomicBool::new(false),
            fenetre_vide: AtomicBool::new(false),
            erreurs_interface: AtomicU32::new(0),
        })
        .manage(avant_ecriture)
        .manage(icone::Presence::new(demarrage_attendu))
        .manage(icone::MenuAppli::new(menu_icone, sur_menu))
        .manage(ouverture::Ouverture::new(sur_ouverture))
        .manage(taches::Taches::default())
        .manage(commandes::ReglagesPrives(reglages_prives))
        .manage(commandes::TitreDeSauvegarde(titre_de_sauvegarde))
        .manage(commandes::DemarrageRepris(reprendre_demarrage))
        .manage(mise_a_jour::Disponible::default())
        .manage(mise_a_jour::Occupation::new(empechement).avec_suspension(suspension))
        // Un lancement qui n'ouvre pas l'appli n'a rien à remettre en place.
        .manage(fermeture::Fermeture::new(avant_de_quitter.filter(|_| ouvre_l_appli)))
        .manage(fermeture::Arret::default())
        .manage(desinstallation::Retraits(retraits));
    #[cfg(feature = "droits")]
    {
        constructeur = constructeur.manage(droits::ProcessusEleve::default());
    }
    // Chaque fenêtre, du socle ou de l'appli, reçoit les réglages de WebView2 du socle (SmartScreen coupé, touches
    // rendues à la page).
    #[cfg(windows)]
    {
        constructeur = constructeur.plugin(webview2::greffon());
    }
    #[cfg(feature = "fichiers")]
    {
        constructeur = constructeur.manage(
            fichiers::Fichiers::new(types_fichiers, &arguments, fichiers_recents)
                .avec_dossiers_recents(dossiers_recents),
        );
    }
    #[cfg(feature = "raccourcis")]
    {
        constructeur = constructeur.manage(raccourcis::Raccourcis::new(raccourcis_declares, sur_raccourci));
    }
    #[cfg(feature = "liens")]
    {
        constructeur = constructeur.manage(liens::Liens::new(hotes_liens));
    }
    #[cfg(feature = "echanges")]
    {
        constructeur = constructeur.manage(echanges::Echanges::new(port_echanges, echanges_proposes));
    }
    // La préparation de l'appli (moteurs, reprise de secrets, écritures) attend l'accord d'installer : l'appli
    // installée se relance, et la joue alors.
    if let Some(preparation) = preparation.filter(|_| ouvre_l_appli) {
        constructeur = preparation(constructeur);
    }
    let du_socle = commandes_du_socle();
    let modules = commandes_des_modules();
    let app = constructeur
        // Un appel va au socle si sa commande est dans COMMANDES, à un module activé si elle est dans sa liste,
        // sinon à l'appli.
        .invoke_handler(move |appel: Invoke<Wry>| {
            let commande = appel.message.command();
            if COMMANDES.contains(&commande) {
                return du_socle(appel);
            }
            match modules.iter().find(|(liste, _)| liste.contains(&commande)) {
                Some((_, module)) => module(appel),
                None => commandes(appel),
            }
        })
        .setup(move |app| {
            autoriser(app.handle())?;
            // Ce lancement est la seule instance : il n'y a rien à fermer.
            if quitter {
                let dossier = &app.state::<Etat>().dossier;
                journal::consigner(dossier, "arrêt", "--quitter : aucune appli ouverte à fermer");
                app.handle().exit(0);
                return Ok(());
            }
            if proposer {
                installation::ouvrir_fenetre(app.handle())?;
            } else {
                ouvrir_principale(app.handle(), !silencieux)?;
                #[cfg(all(windows, feature = "droits"))]
                if silencieux && droits::a_des_permanentes() {
                    droits::rejoindre_le_processus(app.handle());
                }
                #[cfg(feature = "raccourcis")]
                raccourcis::appliquer(app.handle());
                #[cfg(feature = "echanges")]
                echanges::demarrer(app.handle());
            }
            Ok(())
        })
        .build(contexte)
        .map_err(|e| format!("l'interface n'a pas pu démarrer : {e}"))?;
    // La reprise se fait dans l'appli installée, pas pendant la proposition d'installation, et seulement ici : le
    // greffon d'instance unique agit pendant `build`, et un second lancement s'y arrête avant de reprendre à son tour
    // les mêmes données.
    if let Some((ancien, reprendre)) = a_reprendre.filter(|_| !proposer && !quitter) {
        let dossier = app.state::<Etat>().dossier.clone();
        // Lancée à l'ouverture de session, l'appli ne coupe pas la session par une boîte de dialogue.
        if silencieux {
            reprise::au_lancement_silencieux(&dossier, &ancien, reprendre_sans, reprendre);
        } else if let Some(message) = reprise::au_lancement(&dossier, &ancien, reprendre_sans, reprendre) {
            erreur_fatale::avertir(&message);
        }
    }
    app.run(|app, evenement| {
        if let RunEvent::Exit = evenement {
            fermeture::a_l_arret(app);
            let etat = app.state::<Etat>();
            if !etat.installation_proposee {
                journal::consigner(&etat.dossier, "arrêt", "appli fermée");
            }
            #[cfg(feature = "echanges")]
            echanges::arreter(app);
            desinstallation::a_la_sortie(&etat);
            // Proposition refusée : le profil de sa fenêtre, seul reste dans les données, part avec elle.
            if etat.installation_proposee {
                installation::retirer_apres_sortie(&etat.dossier);
            }
        }
    });
    Ok(())
}

/// Les commandes du socle, aiguillées par leur nom. La liste suit `COMMANDES` (voir le test).
fn commandes_du_socle() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commandes::identite,
        commandes::lire_reglages,
        commandes::enregistrer_reglages,
        commandes::lire_journal,
        commandes::quitter,
        commandes::diagnostic,
        demarrage_auto::lire_demarrage_auto,
        demarrage_auto::regler_demarrage_auto,
        icone::etat_menu,
        icone::action_menu,
        icone::action_menu_appli,
        icone::taille_menu,
        installation::infos_installation,
        installation::installer,
        installation::refuser_installation,
        mise_a_jour::mise_a_jour_disponible,
        mise_a_jour::chercher_mise_a_jour,
        mise_a_jour::voir_notes,
        mise_a_jour::installer_mise_a_jour,
        desinstallation::desinstaller,
        desinstallation::fermer_apres_desinstallation,
        desinstallation::retraits,
        commandes::gardes,
        commandes::ouvrir_donnees,
        commandes::lister_sauvegardes,
        commandes::restaurer_sauvegarde,
        commandes::comparer_sauvegarde,
        commandes::bilan_reprise,
        commandes::fenetre_affichee,
        commandes::interface_montee,
        commandes::erreur_interface,
        commandes::apercu_ancienne_version,
        commandes::ranger_ancienne_version,
        commandes::ancienne_version_proposee,
        commandes::rangements_ancienne_version,
        commandes::effacer_ancienne_version,
        taches::annuler_tache,
        taches::lire_taches,
    ]
}

/// Les commandes des modules activés, avec leur liste.
type Module = (&'static [&'static str], Commandes);

fn commandes_des_modules() -> Vec<Module> {
    vec![
        #[cfg(feature = "fichiers")]
        (liste::COMMANDES_FICHIERS, Box::new(fichiers::commandes())),
        #[cfg(feature = "notifications")]
        (
            liste::COMMANDES_NOTIFICATIONS,
            Box::new(notifications::commandes()),
        ),
        #[cfg(feature = "liens")]
        (liste::COMMANDES_LIENS, Box::new(liens::commandes())),
        #[cfg(feature = "raccourcis")]
        (liste::COMMANDES_RACCOURCIS, Box::new(raccourcis::commandes())),
        #[cfg(feature = "echanges")]
        (liste::COMMANDES_ECHANGES, Box::new(echanges::commandes())),
    ]
}

/// La capacité du module « Fichiers et dossiers », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "fichiers"), allow(dead_code))]
const CAPACITE_FICHIERS: &str = include_str!("capacite-fichiers.json");

/// La capacité du module « Notifications », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "notifications"), allow(dead_code))]
const CAPACITE_NOTIFICATIONS: &str = include_str!("capacite-notifications.json");

/// La capacité du module « Liens », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "liens"), allow(dead_code))]
const CAPACITE_LIENS: &str = include_str!("capacite-liens.json");

/// La capacité du module « Raccourcis clavier globaux », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "raccourcis"), allow(dead_code))]
const CAPACITE_RACCOURCIS: &str = include_str!("capacite-raccourcis.json");

/// La capacité du module « Échanges entre applis », ajoutée seulement avec sa fonction.
#[cfg_attr(not(feature = "echanges"), allow(dead_code))]
const CAPACITE_ECHANGES: &str = include_str!("capacite-echanges.json");

/// Chaque module, sa liste de commandes et sa capacité (pour les tests).
#[cfg(test)]
const MODULES_ET_CAPACITES: [(&[&str], &str); 5] = [
    (liste::COMMANDES_FICHIERS, CAPACITE_FICHIERS),
    (liste::COMMANDES_NOTIFICATIONS, CAPACITE_NOTIFICATIONS),
    (liste::COMMANDES_LIENS, CAPACITE_LIENS),
    (liste::COMMANDES_RACCOURCIS, CAPACITE_RACCOURCIS),
    (liste::COMMANDES_ECHANGES, CAPACITE_ECHANGES),
];

/// Les capacités des fenêtres du socle : la fenêtre principale (commandes du socle, barre de titre), la proposition
/// d'installation et le menu de l'icône. Ajoutées au lancement, à côté de celles de l'appli (`capabilities\`), qui
/// n'autorisent que ses propres commandes.
const CAPACITES: [&str; 3] = [
    include_str!("capacite-principale.json"),
    include_str!("capacite-installation.json"),
    include_str!("capacite-menu.json"),
];

fn autoriser(app: &AppHandle) -> tauri::Result<()> {
    for capacite in CAPACITES {
        app.add_capability(capacite)?;
    }
    #[cfg(feature = "fichiers")]
    app.add_capability(CAPACITE_FICHIERS)?;
    #[cfg(feature = "notifications")]
    app.add_capability(CAPACITE_NOTIFICATIONS)?;
    #[cfg(feature = "liens")]
    app.add_capability(CAPACITE_LIENS)?;
    #[cfg(feature = "raccourcis")]
    app.add_capability(CAPACITE_RACCOURCIS)?;
    #[cfg(feature = "echanges")]
    app.add_capability(CAPACITE_ECHANGES)?;
    Ok(())
}

/// La ligne du journal quand l'exe est lancé depuis l'aperçu du zip.
const DEPUIS_L_APERCU: &str = "lancé depuis l'aperçu du zip : décompresser d'abord";

/// La ligne du journal quand WebView2 manque.
const WEBVIEW2_ABSENT: &str = "WebView2 absent : l'appli ne peut pas s'ouvrir";

/// WebView2 est-il installé ? Par la méthode que documente Microsoft, `GetAvailableCoreWebView2BrowserVersionString`
/// (appelée par `tauri::webview_version`) : sans moteur, pas de version.
fn webview2_present() -> bool {
    tauri::webview_version().is_ok_and(|version| !version.trim().is_empty())
}

/// Ce que Windows ajoute autour de la zone de l'interface d'une fenêtre sans cadre : huit pixels invisibles à gauche, à
/// droite et en bas, pour la saisir par le bord, et un en haut. Tauri n'en tient pas compte quand il la réduit à la place
/// libre : elle dépassait d'autant.
const BORD_DE_WINDOWS: LogicalSize<f64> = LogicalSize::new(16.0, 9.0);

/// Ouvre la fenêtre de l'appli et, pour une appli qui sert en arrière-plan, son icône de notification.
///
/// # Errors
/// La fenêtre ou l'icône n'ont pas pu être créées.
pub fn ouvrir_principale(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let cache_webview = app.state::<Etat>().cache_webview.clone();
    let fenetre = WebviewWindowBuilder::new(app, FENETRE, WebviewUrl::default())
        .title(identite::nom())
        .inner_size(1100.0, 740.0)
        .min_inner_size(900.0, 600.0)
        .center()
        // Sur un petit écran, ou un affichage agrandi, elle se réduit à la place libre, barre des tâches comprise : sans
        // cela, sa barre de titre ou ses boutons passaient au-dehors.
        .prevent_overflow_with_margin(BORD_DE_WINDOWS)
        // Sans cadre de Windows : la barre de titre est celle de l'interface (BarreTitre.svelte).
        .decorations(false)
        .visible(visible)
        .theme(Some(Theme::Dark))
        // La couleur du fond de l'appli : pas d'éclair blanc avant le premier affichage.
        .background_color(Color(3, 8, 18, 255))
        .data_directory(cache_webview.clone())
        .build()?;
    surveiller_interface(app);
    #[cfg(feature = "fichiers")]
    fichiers::suivre_depots(&fenetre);
    // Réduite ou rendue à sa taille : l'interface le sait, WebView2 ne le lui dit pas (`document.hidden` reste faux).
    let suivie = fenetre.clone();
    fenetre.on_window_event(move |evenement| {
        if let WindowEvent::Resized(_) = evenement {
            signaler_visibilite(&suivie);
        }
    });
    if identite::en_fond() {
        icone::creer(app, cache_webview)?;
        // Fermer la fenêtre ne suffit pas à arrêter l'appli : elle reste dans son icône.
        let rangee = fenetre.clone();
        fenetre.on_window_event(move |evenement| {
            if let WindowEvent::CloseRequested { api, .. } = evenement {
                // Sans interface, le menu de l'icône est vide lui aussi : « Quitter » n'est nulle part, et relancer l'exe
                // ne ferait que ramener la même fenêtre. Une interface venue en retard rend sa place à l'icône.
                let etat = rangee.state::<Etat>();
                if etat.fenetre_vide.load(Ordering::SeqCst) && !etat.interface_montee.load(Ordering::SeqCst) {
                    rangee.app_handle().exit(0);
                    return;
                }
                api.prevent_close();
                let _ = rangee.hide();
                signaler_visibilite(&rangee);
            }
        });
    }
    // Une requête vers GitHub, puis une par jour en fond, si le réglage le permet ; aucune installation sans accord.
    let dossier = app.state::<Etat>().dossier.clone();
    mise_a_jour::veiller(app, &dossier);
    if visible {
        ouverture::annoncer(app, FENETRE);
    }
    Ok(())
}

/// L'Explorateur de Windows, qui ouvre une page dans le navigateur par défaut, par son chemin entier : un nom seul
/// serait d'abord cherché à côté de l'exe de l'appli. Comme `cmd.exe` et `schtasks.exe` ailleurs dans le socle.
pub(crate) fn explorateur() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let systeme = crate::demarrage::windows::systeme32();
        let windows = systeme.parent().map_or_else(
            || std::path::PathBuf::from(r"C:\Windows"),
            std::path::Path::to_path_buf,
        );
        windows.join("explorer.exe")
    }
    #[cfg(not(windows))]
    {
        std::path::PathBuf::from("explorer")
    }
}

/// Ramène au premier plan la fenêtre ouverte (celle de l'appli, ou la proposition d'installation), même réduite
/// ou cachée. Celle de l'appli appelle [`Appli::sur_ouverture`].
pub fn ramener(app: &AppHandle) {
    let fenetre = app
        .get_webview_window(FENETRE)
        .or_else(|| app.get_webview_window(installation::FENETRE_INSTALLATION));
    if let Some(fenetre) = fenetre {
        // Chaque étape est indépendante : si l'une échoue, les autres ramènent quand même la fenêtre.
        let _ = fenetre.unminimize();
        let _ = fenetre.show();
        let _ = fenetre.set_focus();
        signaler_visibilite(&fenetre);
        ouverture::annoncer(app, fenetre.label());
    }
}

/// Le temps laissé à l'interface de la fenêtre principale pour se monter, même sur un PC lent qui prépare WebView2 au
/// premier lancement.
const DELAI_INTERFACE: std::time::Duration = std::time::Duration::from_secs(30);

/// Une fenêtre vide ne se voit ni dans les tests ni dans la CI : une bibliothèque qui échoue au chargement (Aria
/// Pilote : `freezePrototype` et une dépendance qui écrit sur un prototype) arrête toute l'interface, sans erreur côté
/// Rust. Si l'interface ne s'est pas annoncée (`interface_montee`) après [`DELAI_INTERFACE`], une ligne « plantage »
/// va au journal et une boîte de Windows le dit ; l'appli continue de tourner, jusqu'à la fermeture de sa fenêtre.
fn surveiller_interface(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DELAI_INTERFACE);
        let etat = app.state::<Etat>();
        if etat.interface_montee.load(Ordering::SeqCst) {
            return;
        }
        let ligne = format!(
            "l'interface ne s'est pas chargée en {} s : la fenêtre est restée vide",
            DELAI_INTERFACE.as_secs()
        );
        journal::consigner(&etat.dossier, crate::plantage::GENRE, &ligne);
        etat.fenetre_vide.store(true, Ordering::SeqCst);
        let cachee = app
            .get_webview_window(FENETRE)
            .is_some_and(|fenetre| !fenetre.is_visible().unwrap_or(true));
        erreur_fatale::afficher(&texte_fenetre_vide(&ligne, etat.dossier.racine(), cachee));
    });
}

/// Ce que dit la boîte d'une fenêtre restée vide. La croix est celle de l'interface : le texte dit comment fermer la
/// fenêtre sans elle, et d'abord comment la montrer si elle est rangée dans l'icône de notification.
fn texte_fenetre_vide(ligne: &str, dossier: &Path, cachee: bool) -> String {
    let montrer = if cachee {
        "clique sur son icône près de l'horloge, puis "
    } else {
        ""
    };
    format!(
        "Sa fenêtre est restée vide : {ligne}. Le journal le note (journal.json, dans {}).\n\nPour l'arrêter, {montrer}fais \
         un clic droit sur son bouton de la barre des tâches et choisis « Fermer la fenêtre ». Relance-la ensuite ; si ça \
         recommence, signale-le avec ce fichier.",
        dossier.display()
    )
}

/// L'événement qui dit à l'interface si la fenêtre principale est affichée, ni réduite ni rangée dans l'icône : le
/// fond animé, et tout ce qui travaille pour l'affichage, s'y met en pause (contrat, « Sobriété »). WebView2 garde
/// `document.hidden` à faux quand la fenêtre est réduite : la pause ne peut pas compter sur lui.
pub const VISIBILITE: &str = "visibilite";

/// La fenêtre est-elle affichée ? Ni cachée, ni réduite ; une lecture qui échoue la compte affichée.
pub(crate) fn affichee(fenetre: &tauri::WebviewWindow) -> bool {
    fenetre.is_visible().unwrap_or(true) && !fenetre.is_minimized().unwrap_or(false)
}

/// Dit à la fenêtre principale si elle est affichée (événement [`VISIBILITE`]).
fn signaler_visibilite(fenetre: &tauri::WebviewWindow) {
    let _ = fenetre.emit_to(FENETRE, VISIBILITE, affichee(fenetre));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les commandes de `generate_handler!`, lues dans ce fichier.
    fn commandes_du_gestionnaire() -> Vec<String> {
        let source = include_str!("mod.rs");
        // La liste du gestionnaire, pas l'exemple de la documentation : celle de `commandes_du_socle`.
        let fonction = source.find("fn commandes_du_socle").unwrap();
        let marque = "generate_handler![";
        let debut = fonction + source[fonction..].find(marque).unwrap() + marque.len();
        let fin = debut + source[debut..].find(']').unwrap();
        source[debut..fin]
            .split(',')
            .filter_map(|c| c.trim().rsplit("::").next())
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// La barre de titre est celle de l'interface : quand elle n'a pas chargé, le texte dit comment fermer la fenêtre
    /// sans sa croix, et d'abord comment la montrer si elle est rangée dans l'icône.
    #[test]
    fn une_fenetre_vide_dit_comment_se_fermer() {
        let dossier = Path::new(r"C:\Profil\.Aria-Essai");
        let vue = texte_fenetre_vide("rien en 30 s", dossier, false);
        for attendu in ["rien en 30 s", r"C:\Profil\.Aria-Essai", "barre des tâches"] {
            assert!(vue.contains(attendu), "{attendu} : {vue}");
        }
        assert!(!vue.contains("horloge"), "{vue}");
        let cachee = texte_fenetre_vide("rien en 30 s", dossier, true);
        assert!(cachee.contains("près de l'horloge"), "{cachee}");
    }

    /// Une appli en arrière-plan se range dans son icône quand on ferme sa fenêtre. Sans interface, le menu de l'icône
    /// est vide lui aussi : la fermeture doit alors l'arrêter, sinon elle ne se quitte plus. Une interface qui a fini
    /// par se monter, sur un PC lent, garde le rangement.
    #[test]
    fn fermer_une_fenetre_vide_arrete_l_appli_en_arriere_plan() {
        let source = include_str!("mod.rs");
        let fermeture = source.find("WindowEvent::CloseRequested { api, .. }").unwrap();
        let rangement = fermeture + source[fermeture..].find("api.prevent_close()").unwrap();
        let avant = &source[fermeture..rangement];
        assert!(
            avant.contains("fenetre_vide") && avant.contains("!etat.interface_montee"),
            "{avant}"
        );
    }

    /// Un nom seul est d'abord cherché par Windows dans le dossier de l'exe de l'appli : l'Explorateur se lance par son
    /// chemin entier, dans le dossier de Windows.
    #[cfg(windows)]
    #[test]
    fn l_explorateur_se_lance_par_son_chemin_entier() {
        let chemin = explorateur();
        assert!(chemin.is_absolute(), "{}", chemin.display());
        assert_eq!(chemin.file_name().and_then(|n| n.to_str()), Some("explorer.exe"));
        assert!(chemin.is_file(), "{}", chemin.display());
        let windows = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .unwrap();
        assert!(
            chemin.starts_with(&windows),
            "{} n'est pas dans {}",
            chemin.display(),
            windows.display()
        );
    }

    #[cfg(feature = "droits")]
    #[test]
    fn une_appli_elevee_ne_prend_pas_webview2_dans_l_environnement() {
        for nom in [
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            "WebView2_Additional_Browser_Arguments",
        ] {
            assert!(nom_de_webview2(nom), "{nom}");
        }
        for nom in ["PATH", "WEBVIEW2", "ARIA_WEBVIEW2_X"] {
            assert!(!nom_de_webview2(nom), "{nom}");
        }
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_ne_demarre_pas_sans_protection() {
        assert!(super::lancement_protege(None).is_err());
        assert!(super::lancement_protege(Some(&Err("refus".to_owned()))).is_err());
        assert!(super::lancement_protege(Some(&Ok(()))).is_ok());
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_refuse_un_dossier_modifiable_sans_droits() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        assert_eq!(
            non_reservee(&dossier),
            None,
            "une appli ordinaire n'est pas concernée"
        );
        let programme = temp.path().join("programme");
        std::fs::create_dir_all(&programme).unwrap();
        let raison = non_reservee(&dossier.avec_programme_reserve(programme)).unwrap();
        assert!(raison.starts_with("l'appli ne se lance pas"), "{raison}");
    }

    #[cfg(all(windows, feature = "droits"))]
    #[test]
    fn une_appli_elevee_accepte_un_dossier_reserve_encore_vide() {
        // Avant la première installation, ni liste ni exe : `Program Files` lui-même, réservé et sans eux.
        let programmes = crate::reserve::windows::programmes().unwrap();
        let dossier = Dossier::a("donnees").avec_programme_reserve(programmes);
        assert_eq!(non_reservee(&dossier), None);
    }

    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let mut gestionnaire: Vec<String> = commandes_du_gestionnaire()
            .iter()
            .map(|c| format!("socle_{c}"))
            .collect();
        let mut liste: Vec<String> = COMMANDES.iter().map(|c| (*c).to_owned()).collect();
        gestionnaire.sort();
        liste.sort();
        assert_eq!(gestionnaire, liste);
    }

    /// Les commandes du socle, lues dans ses sources : le nom que voit l'interface (`rename`), et la fonction Rust.
    fn commandes_des_sources() -> Vec<(Option<String>, String)> {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("fenetre");
        let mut trouvees = Vec::new();
        for fichier in std::fs::read_dir(dossier).unwrap() {
            let source = std::fs::read_to_string(fichier.unwrap().path()).unwrap();
            let mut attente: Option<Option<String>> = None;
            // Une ligne qui commence par l'attribut : ni un commentaire, ni ce test.
            for ligne in source.lines().map(str::trim) {
                if ligne.starts_with("#[tauri::command") {
                    let nom = ligne
                        .split("rename = \"")
                        .nth(1)
                        .and_then(|r| r.split('"').next());
                    attente = Some(nom.map(str::to_owned));
                } else if let Some(reste) = ligne.split("fn ").nth(1).filter(|_| !ligne.starts_with("//"))
                    && let Some(nom) = attente.take()
                {
                    trouvees.push((nom, reste.split('(').next().unwrap().to_owned()));
                }
            }
        }
        trouvees
    }

    /// Le socle répond avant l'appli : une commande du socle qui porterait le nom d'une commande d'appli la masquerait
    /// sans rien dire (issue #218). Le préfixe « socle_ » lui est réservé.
    #[test]
    fn chaque_commande_du_socle_porte_son_prefixe() {
        let mut vues = Vec::new();
        for (nom, fonction) in commandes_des_sources() {
            assert_eq!(
                nom,
                Some(format!("socle_{fonction}")),
                "#[tauri::command] de {fonction}"
            );
            vues.push(format!("socle_{fonction}"));
        }
        let mut liste: Vec<String> = COMMANDES
            .iter()
            .chain(liste::MODULES.iter().flat_map(|(_, commandes)| commandes.iter()))
            .map(|c| (*c).to_owned())
            .collect();
        vues.sort();
        liste.sort();
        assert_eq!(vues, liste);
    }

    /// Les commandes citées par une capacité, hors `core:`.
    fn citees(capacite: &str) -> Vec<String> {
        let json: serde_json::Value = serde_json::from_str(capacite).unwrap();
        json["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .filter(|p| !p.starts_with("core:"))
            .map(|p| p.strip_prefix("allow-").unwrap().replace('-', "_"))
            .collect()
    }

    #[test]
    fn les_capacites_ne_citent_que_des_commandes_du_socle() {
        for capacite in CAPACITES {
            for commande in citees(capacite) {
                assert!(COMMANDES.contains(&commande.as_str()), "{commande}");
            }
        }
    }

    #[test]
    fn chaque_module_a_sa_capacite_complete() {
        assert_eq!(MODULES_ET_CAPACITES.len(), liste::MODULES.len());
        for (commandes, capacite) in MODULES_ET_CAPACITES {
            let mut vues = citees(capacite);
            let mut attendues: Vec<String> = commandes.iter().map(|c| (*c).to_owned()).collect();
            vues.sort();
            attendues.sort();
            assert_eq!(vues, attendues);
        }
        // Aucune commande d'un module dans la liste toujours publiée, ni dans deux modules.
        let mut vues = std::collections::HashSet::new();
        for (_, commandes) in liste::MODULES {
            for commande in *commandes {
                assert!(!COMMANDES.contains(commande), "{commande}");
                assert!(vues.insert(*commande), "{commande}");
            }
        }
    }

    #[test]
    fn les_capacites_se_lisent() {
        for capacite in CAPACITES
            .iter()
            .chain(MODULES_ET_CAPACITES.iter().map(|(_, c)| c))
        {
            assert!(
                capacite
                    .parse::<tauri::utils::acl::capability::CapabilityFile>()
                    .is_ok()
            );
        }
    }
}

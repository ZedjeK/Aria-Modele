//! Les réglages de l'appli, enregistrés dans `reglages.json`. Jamais de secret ici : ils vont dans `secrets\`.
//!
//! Le fichier porte le numéro de son format, se lit champ par champ (un champ illisible prend sa valeur par défaut
//! sans emporter les autres) et n'est jamais réécrit sans copie s'il ne se relisait pas tel quel. Une clé que cette
//! version ne connaît pas y reste. L'appli range ses propres réglages sous la clé `appli`.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::map::Entry;

use crate::{Dossier, Erreur, differences, donnees, journal, sauvegardes};

/// Vitesse du fond animé. Dans le fichier : « lente », « normale », « rapide ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vitesse {
    Lente,
    #[default]
    Normale,
    Rapide,
}

/// Une valeur inconnue, ou qui n'est pas du texte, donne « normale » : un fichier modifié à la main ne casse rien.
impl<'de> Deserialize<'de> for Vitesse {
    fn deserialize<D: Deserializer<'de>>(entree: D) -> Result<Self, D::Error> {
        let valeur = serde_json::Value::deserialize(entree)?;
        Ok(
            match valeur.as_str().map(|s| s.trim().to_lowercase()).as_deref() {
                Some("lente") => Self::Lente,
                Some("rapide") => Self::Rapide,
                _ => Self::Normale,
            },
        )
    }
}

/// Le fond animé, réglages obligatoires de toute appli Aria : `fond.actif`, `fond.vitesse`, `fond.minimum` et
/// `fond.maximum` (nombre d'éléments tirés au hasard à chaque passage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesFond {
    pub actif: bool,
    pub vitesse: Vitesse,
    pub minimum: i64,
    pub maximum: i64,
}

impl ReglagesFond {
    /// Le moins d'éléments qu'un passage puisse tirer.
    pub const ELEMENTS_MIN: i64 = 1;
    /// Le plus d'éléments qu'un passage puisse tirer.
    pub const ELEMENTS_MAX: i64 = 12;

    /// Bornes ramenées entre 1 et 12, et remises dans l'ordre si le fichier les a inversées.
    #[must_use]
    pub fn assaini(self) -> Self {
        let bas = self.minimum.clamp(Self::ELEMENTS_MIN, Self::ELEMENTS_MAX);
        let haut = self.maximum.clamp(Self::ELEMENTS_MIN, Self::ELEMENTS_MAX);
        Self {
            minimum: bas.min(haut),
            maximum: bas.max(haut),
            ..self
        }
    }
}

/// Le nombre d'éléments par passage que l'appli choisit pour le premier lancement (`Appli::fond_par_defaut`) ; sans
/// choix, de 2 à 5.
static FOND_PAR_DEFAUT: OnceLock<(i64, i64)> = OnceLock::new();

/// Les bornes par défaut sont-elles acceptables ? Entre 1 et 12, le minimum pas au-dessus du maximum.
///
/// # Errors
/// La raison du refus.
pub fn verifier_fond_par_defaut(minimum: i64, maximum: i64) -> Result<(), String> {
    let bornes = ReglagesFond::ELEMENTS_MIN..=ReglagesFond::ELEMENTS_MAX;
    if !bornes.contains(&minimum) || !bornes.contains(&maximum) || minimum > maximum {
        return Err(format!(
            "fond par défaut : de {minimum} à {maximum} éléments, alors qu'il faut entre {} et {}, le minimum d'abord",
            ReglagesFond::ELEMENTS_MIN,
            ReglagesFond::ELEMENTS_MAX
        ));
    }
    Ok(())
}

/// Fixe, une fois par lancement et avant toute lecture des réglages, le nombre d'éléments du fond que prennent des
/// réglages neufs (premier lancement, ou champ absent du fichier). Les réglages déjà enregistrés ne changent pas.
///
/// # Errors
/// Des bornes refusées ([`verifier_fond_par_defaut`]), ou un second appel.
pub fn definir_fond_par_defaut(minimum: i64, maximum: i64) -> Result<(), String> {
    verifier_fond_par_defaut(minimum, maximum)?;
    FOND_PAR_DEFAUT
        .set((minimum, maximum))
        .map_err(|_| "fond par défaut déjà fixé pour ce lancement".to_owned())
}

impl Default for ReglagesFond {
    fn default() -> Self {
        let (minimum, maximum) = FOND_PAR_DEFAUT.get().copied().unwrap_or((2, 5));
        Self {
            actif: true,
            vitesse: Vitesse::Normale,
            minimum,
            maximum,
        }
    }
}

/// Le numéro du format de `reglages.json`, écrit dans le fichier. Il monte quand un réglage change de sens ou de
/// forme ; [`Reglages::depuis_valeur`] reprend alors les anciens formats (migration).
pub const FORMAT: u64 = 1;

/// Le nombre de fichiers récents gardés par défaut ; les Paramètres proposent 10, 20 ou 50.
pub const FICHIERS_RECENTS_PAR_DEFAUT: u32 = 20;

/// Le plus grand nombre de fichiers récents accepté.
pub const FICHIERS_RECENTS_MAX: u32 = 100;

/// Les réglages de l'appli. Ceux du socle sont des champs ; ceux de l'appli vivent sous la clé `appli` du fichier
/// (voir [`Reglages::de_l_appli`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reglages {
    /// Le format du fichier : toujours [`FORMAT`] à l'écriture.
    pub format: u64,

    /// Fond animé ; absent du fichier, c'est celui par défaut.
    pub fond: ReglagesFond,

    /// Chercher une nouvelle version au lancement : une requête vers l'API GitHub. Décoché : plus aucune connexion
    /// pour ça.
    #[serde(rename = "chercherMisesAJour")]
    pub chercher_mises_a_jour: bool,

    /// L'assistant de premier lancement a été vu (terminé ou passé) : il ne s'ouvre plus de lui-même.
    #[serde(rename = "assistantVu")]
    pub assistant_vu: bool,

    /// Les notifications de Windows (module `notifications`) : décochées, l'appli n'en montre plus aucune.
    pub notifications: bool,

    /// Les raccourcis globaux choisis par l'utilisateur (module `raccourcis`) : identifiant → combinaison
    /// (`Ctrl+Alt+K`), ou texte vide pour un raccourci désactivé. Un identifiant absent garde celui de l'appli.
    pub raccourcis: std::collections::BTreeMap<String, String>,

    /// Le nombre de fichiers récents gardés (module `fichiers`, `Appli::fichiers_recents`), entre 1 et 100.
    #[serde(rename = "fichiersRecents")]
    pub fichiers_recents: u32,

    /// Les réglages propres à l'appli, gardés tels quels : un objet JSON.
    pub appli: serde_json::Map<String, Value>,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            format: FORMAT,
            fond: ReglagesFond::default(),
            chercher_mises_a_jour: true,
            assistant_vu: false,
            notifications: true,
            raccourcis: std::collections::BTreeMap::new(),
            fichiers_recents: FICHIERS_RECENTS_PAR_DEFAUT,
            appli: serde_json::Map::new(),
        }
    }
}

/// Une lecture de réglages : ce qui a été retenu, et si le texte se relisait tel quel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lecture {
    pub reglages: Reglages,
    /// Faux si un champ a pris sa valeur par défaut faute d'être lisible, si le texte n'était pas un objet JSON, ou
    /// s'il vient d'un format plus récent : le réécrire perdrait quelque chose. Les valeurs de l'appli n'y comptent
    /// pas : seul le type qu'elle leur donne dit si elles se lisent (voir [`Reglages::de_l_appli`]).
    pub intacte: bool,
}

/// Lit un champ ; sa valeur par défaut s'il manque, et `intacte` passe à faux s'il est illisible.
fn champ<T: DeserializeOwned>(
    objet: &serde_json::Map<String, Value>,
    cle: &str,
    defaut: T,
    intacte: &mut bool,
) -> T {
    match objet.get(cle) {
        None => defaut,
        Some(valeur) => serde_json::from_value(valeur.clone()).unwrap_or_else(|_| {
            *intacte = false;
            defaut
        }),
    }
}

/// Un objet JSON.
type Objet = serde_json::Map<String, Value>;

/// Le contenu de `reglages.json` : les réglages, puis les clés que cette version ne connaît pas.
#[derive(Serialize)]
struct Contenu<'a> {
    #[serde(flatten)]
    reglages: &'a Reglages,
    #[serde(flatten)]
    inconnues: Objet,
}

/// Les valeurs de l'appli que [`Reglages::de_l_appli`] n'a pas su lire, avec leur clé : l'écriture garde une copie du
/// fichier avant d'en remplacer une.
static ILLISIBLES: Mutex<Vec<(String, Value)>> = Mutex::new(Vec::new());

/// Ce que `passe` accepte de `objet`, ajouté clé par clé ; d'un objet refusé en entier, ce qui passe à l'intérieur.
/// Rien si même un objet vide est refusé : le type a un champ obligatoire, ou n'est pas un objet.
fn lisible(objet: &Objet, passe: &dyn Fn(&Objet) -> bool) -> Option<Objet> {
    let mut garde = Objet::new();
    if !passe(&garde) {
        return None;
    }
    for (cle, valeur) in objet {
        let avec = |essayee: Value| {
            let mut essai = garde.clone();
            essai.insert(cle.clone(), essayee);
            essai
        };
        let essai = avec(valeur.clone());
        if passe(&essai) {
            garde = essai;
        } else if let Some(dedans) = valeur.as_object()
            && let Some(dedans) = lisible(dedans, &|sous| passe(&avec(Value::Object(sous.clone()))))
        {
            garde.insert(cle.clone(), Value::Object(dedans));
        }
    }
    Some(garde)
}

impl ReglagesFond {
    /// Lit le fond champ par champ (voir [`Reglages::depuis_valeur`]).
    fn depuis_valeur(valeur: &Value, intacte: &mut bool) -> Self {
        let defaut = Self::default();
        let Some(objet) = valeur.as_object() else {
            *intacte = false;
            return defaut;
        };
        Self {
            actif: champ(objet, "actif", defaut.actif, intacte),
            // Vitesse se lit toujours (une valeur inconnue donne « normale ») : elle ne rend pas le fichier abîmé.
            vitesse: champ(objet, "vitesse", defaut.vitesse, intacte),
            minimum: champ(objet, "minimum", defaut.minimum, intacte),
            maximum: champ(objet, "maximum", defaut.maximum, intacte),
        }
    }
}

/// La trace d'une reprise faite (module `reprise`), au premier niveau de `reglages.json` : elle survit à un ménage de
/// `sauvegardes\`. Ce n'est pas un réglage : [`Reglages`] ne la porte pas, et chaque enregistrement la garde.
const REPRISE_FAITE: &str = "donneesReprises";

fn porte_la_trace(fichier: &Value) -> bool {
    fichier.get(REPRISE_FAITE) == Some(&Value::Bool(true))
}

/// Une reprise des données est-elle notée dans `reglages.json` ? Un fichier absent, ou qui n'est pas du JSON, n'en note
/// aucune.
///
/// # Errors
/// Le fichier est là, mais ne s'ouvre pas : rien ne dit s'il porte la trace.
pub(crate) fn reprise_tracee(dossier: &Dossier) -> io::Result<bool> {
    let texte = donnees::lire_avec_patience(&dossier.reglages(), std::thread::sleep)?;
    let fichier = texte.and_then(|texte| serde_json::from_slice(&texte).ok());
    Ok(fichier.is_some_and(|fichier| porte_la_trace(&fichier)))
}

/// Note dans `reglages.json` que les données de l'ancienne version ont été reprises. Rien d'autre n'y change : un fichier
/// absent ne reçoit que cette trace et le numéro de format, et un fichier qui n'est pas un objet JSON reste tel quel.
///
/// # Errors
/// [`Erreur::Fichier`] si le fichier ne s'ouvre ou ne s'écrit pas.
pub(crate) fn tracer_reprise(dossier: &Dossier) -> Result<(), Erreur> {
    let _verrou = Reglages::verrouiller();
    let chemin = dossier.reglages();
    let mut fichier: Value = match donnees::lire_avec_patience(&chemin, std::thread::sleep) {
        Ok(Some(texte)) => serde_json::from_slice(&texte).unwrap_or_default(),
        Ok(None) => serde_json::json!({ "format": FORMAT }),
        Err(e) => return Err(Erreur::fichier("lecture de", chemin, e)),
    };
    if porte_la_trace(&fichier) {
        return Ok(());
    }
    let Some(objet) = fichier.as_object_mut() else {
        return Ok(());
    };
    objet.insert(REPRISE_FAITE.to_owned(), Value::Bool(true));
    let texte = serde_json::to_string_pretty(&fichier)
        .map_err(|e| Erreur::fichier("préparation de", &chemin, e.into()))?;
    donnees::ecrire_entier(&chemin, texte.as_bytes())
}

/// Ajoute à `fichier` les clés de `defaut` qu'il n'a pas : l'appli y lit déjà ces valeurs, les écrire n'est pas un
/// changement.
fn completer(fichier: &mut Value, defaut: Value) {
    let (Value::Object(fichier), Value::Object(defaut)) = (fichier, defaut) else {
        return;
    };
    for (cle, valeur) in defaut {
        match fichier.entry(cle) {
            Entry::Occupied(mut present) => completer(present.get_mut(), valeur),
            Entry::Vacant(absent) => {
                absent.insert(valeur);
            }
        }
    }
}

/// Posé au lancement : les valeurs des réglages de l'appli ne vont pas au journal.
static PRIVES: AtomicBool = AtomicBool::new(false);

/// Deux écritures des réglages en même temps n'en perdent aucune : tout « lire, changer, écrire » prend ce verrou.
static VERROU: Mutex<()> = Mutex::new(());

/// Les réglages de l'appli (clé `appli`) sont privés : le journal n'en note que les noms. Fait par `fenetre::lancer`
/// pour `Appli::diagnostic_sans_reglages_propres` ; un outil en ligne de commande de l'appli qui enregistre des
/// réglages l'appelle lui-même.
pub fn declarer_prives() {
    PRIVES.store(true, Ordering::Relaxed);
}

/// Le texte de `reglages.json`, `None` s'il n'existe pas encore. Un fichier qu'un autre programme tient se relit
/// quelques instants, puis rend une erreur.
fn texte_en_place(chemin: &Path) -> io::Result<Option<String>> {
    let octets = donnees::lire_avec_patience(chemin, std::thread::sleep)?;
    let texte = octets.map(String::from_utf8).transpose();
    texte.map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

impl Reglages {
    /// Valeurs ramenées dans leurs bornes.
    #[must_use]
    pub fn assaini(self) -> Self {
        Self {
            format: FORMAT,
            fond: self.fond.assaini(),
            fichiers_recents: self.fichiers_recents.clamp(1, FICHIERS_RECENTS_MAX),
            ..self
        }
    }

    /// Lit des réglages champ par champ : un champ illisible prend sa valeur par défaut sans emporter les autres.
    pub fn depuis_valeur(valeur: &Value) -> Lecture {
        let mut intacte = true;
        let Some(objet) = valeur.as_object() else {
            return Lecture {
                reglages: Self::default(),
                intacte: false,
            };
        };
        let defaut = Self::default();
        // Format absent : un fichier écrit avant les numéros de format, qui se lit comme le format 1.
        let format: u64 = champ(objet, "format", 1, &mut intacte);
        if format > FORMAT {
            // Écrit par une version plus récente de l'appli : lu au mieux, mais pas réécrit sans sauvegarde.
            intacte = false;
        }
        let reglages = Self {
            format: FORMAT,
            fond: objet.get("fond").map_or(defaut.fond, |fond| {
                ReglagesFond::depuis_valeur(fond, &mut intacte)
            }),
            chercher_mises_a_jour: champ(
                objet,
                "chercherMisesAJour",
                defaut.chercher_mises_a_jour,
                &mut intacte,
            ),
            assistant_vu: champ(objet, "assistantVu", defaut.assistant_vu, &mut intacte),
            notifications: champ(objet, "notifications", defaut.notifications, &mut intacte),
            raccourcis: champ(objet, "raccourcis", defaut.raccourcis, &mut intacte),
            fichiers_recents: champ(objet, "fichiersRecents", defaut.fichiers_recents, &mut intacte),
            appli: champ(objet, "appli", defaut.appli, &mut intacte),
        };
        Lecture {
            reglages: reglages.assaini(),
            intacte,
        }
    }

    /// Lit un texte JSON (voir [`Reglages::depuis_valeur`]).
    pub fn lire_json(texte: &str) -> Lecture {
        serde_json::from_str::<Value>(texte).map_or_else(
            |_| Lecture {
                reglages: Self::default(),
                intacte: false,
            },
            |valeur| Self::depuis_valeur(&valeur),
        )
    }

    /// Réglages lus dans un texte JSON ; un champ illisible prend sa valeur par défaut.
    pub fn depuis_json(texte: &str) -> Self {
        Self::lire_json(texte).reglages
    }

    /// Les réglages à écrire quand la fenêtre enregistre : `actuels` (le fichier) plus ce qui a changé entre `avant`
    /// (ce que la fenêtre avait lu) et `nouveaux` (ce qu'elle envoie). La fenêtre garde les réglages lus à son
    /// ouverture : sans cette fusion, elle écraserait ce que l'appli a enregistré depuis. La fusion descend dans les
    /// objets (`appli`, `raccourcis`, `fond`) ; une liste ou une valeur se remplace en entier.
    ///
    /// # Errors
    /// Des réglages qui ne passent pas en JSON.
    pub fn fusionner(avant: &Self, nouveaux: &Self, actuels: &Self) -> Result<Self, serde_json::Error> {
        let fusion = fusionner_valeurs(
            &serde_json::to_value(avant)?,
            &serde_json::to_value(nouveaux)?,
            &serde_json::to_value(actuels)?,
        );
        serde_json::from_value(fusion)
    }

    /// Le texte JSON du fichier, indenté pour rester lisible à la main.
    ///
    /// # Errors
    /// Seulement si la sérialisation échoue, ce qui n'arrive pas avec ces types.
    pub fn vers_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.clone().assaini())
    }

    /// Lit le fichier ; un fichier absent donne les réglages par défaut, et compte comme intact.
    pub fn lire(dossier: &Dossier) -> Lecture {
        match texte_en_place(&dossier.reglages()) {
            Ok(Some(texte)) => Self::lire_json(&texte),
            Ok(None) => Lecture {
                reglages: Self::default(),
                intacte: true,
            },
            Err(_) => Lecture {
                reglages: Self::default(),
                intacte: false,
            },
        }
    }

    /// Réglages enregistrés ; un champ absent ou illisible prend sa valeur par défaut.
    pub fn charger(dossier: &Dossier) -> Self {
        Self::lire(dossier).reglages
    }

    /// Les réglages en place, à changer puis à réécrire sous le verrou. Un fichier absent ou abîmé donne ceux par défaut
    /// (abîmé, il est copié avant d'être remplacé).
    ///
    /// # Errors
    /// Un autre programme tient le fichier. Le prendre pour vide mettrait les réglages par défaut à la place des vrais.
    fn relire(dossier: &Dossier) -> Result<Self, Erreur> {
        let chemin = dossier.reglages();
        match texte_en_place(&chemin) {
            Ok(texte) => Ok(texte.map_or_else(Self::default, |texte| Self::lire_json(&texte).reglages)),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => Ok(Self::default()),
            Err(e) => Err(Erreur::fichier("lecture de", &chemin, e)),
        }
    }

    /// Enregistre les réglages, assainis, sans jamais laisser un fichier à moitié écrit. Si le fichier en place ne
    /// se relisait pas tel quel (champ illisible, format plus récent, valeur que [`Self::de_l_appli`] n'a pas su lire
    /// et que ces réglages remplacent) ou n'a pas de numéro de format (une ancienne version dont la reprise n'a pas
    /// eu lieu), il est d'abord sauvegardé, et le journal le dit : rien ne se perd sans copie. Une clé que cette
    /// version ne connaît pas, écrite par une plus récente, reste telle quelle.
    ///
    /// # Errors
    /// [`Erreur::Fichier`] si la sauvegarde ou l'écriture échoue ; l'ancien fichier reste alors intact.
    pub fn enregistrer(&self, dossier: &Dossier) -> Result<(), Erreur> {
        let _verrou = Self::verrouiller();
        self.enregistrer_sous_verrou(dossier)
    }

    /// [`Self::enregistrer`], le verrou déjà pris (voir [`Self::verrouiller`]).
    fn enregistrer_sous_verrou(&self, dossier: &Dossier) -> Result<(), Erreur> {
        let chemin = dossier.reglages();
        let avant: Option<Value> = match texte_en_place(&chemin) {
            Ok(Some(lu)) => serde_json::from_str(&lu).ok(),
            // Pas encore de fichier : l'appli tournait sur ses réglages par défaut, le premier changement compte.
            Ok(None) => Self::default()
                .vers_json()
                .ok()
                .and_then(|texte| serde_json::from_str(&texte).ok()),
            Err(_) => None,
        };
        // Jugé sur cette lecture, dont viennent aussi les clés à garder : un fichier qu'elle n'a pas pu lire se copie
        // avant tout.
        let raison = if !chemin.is_file() {
            None
        } else if avant
            .as_ref()
            .is_none_or(|v| !Self::depuis_valeur(v).intacte || self.remplace_une_valeur_illisible(v))
        {
            Some("ne se relisait pas tel quel")
        } else if avant.as_ref().is_some_and(|v| v.get("format").is_none()) {
            Some("n'avait pas de numéro de format")
        } else {
            None
        };
        if let Some(raison) = raison {
            let copie = sauvegardes::sauvegarder(dossier, &chemin)?;
            journal::consigner(
                dossier,
                "réglages",
                &format!("reglages.json {raison} : copie gardée dans {}", copie.display()),
            );
        }
        let texte = self
            .par_dessus(avant.as_ref())
            .map_err(|e| Erreur::fichier("préparation de", &chemin, e.into()))?;
        donnees::ecrire_entier(&chemin, texte.as_bytes())?;
        // Le journal dit quels réglages ont changé, avec l'avant et l'après.
        if let (Some(mut avant), Ok(apres)) = (avant, serde_json::from_str::<Value>(&texte)) {
            completer(
                &mut avant,
                serde_json::to_value(Self::default()).unwrap_or_default(),
            );
            let differences = if PRIVES.load(Ordering::Relaxed) {
                differences::entre_sans_les_valeurs_de(&avant, &apres, "appli")
            } else {
                differences::entre(&avant, &apres)
            };
            if !differences.is_empty() {
                journal::consigner(dossier, "réglages", &differences::resumer(&differences, 8));
            }
        }
        Ok(())
    }

    /// Écrire ces réglages remplacerait-il, dans le fichier en place, une valeur que [`Self::de_l_appli`] n'a pas su
    /// lire ?
    fn remplace_une_valeur_illisible(&self, en_place: &Value) -> bool {
        let illisibles = ILLISIBLES.lock().unwrap_or_else(PoisonError::into_inner);
        illisibles.iter().any(|(cle, valeur)| {
            en_place.get("appli").and_then(|appli| appli.get(cle)) == Some(valeur)
                && self.appli.get(cle) != Some(valeur)
        })
    }

    /// Le texte à écrire à la place du fichier `en_place` : ces réglages, qui écrivent toujours toutes leurs clés, plus
    /// celles que cette version ne connaît pas. Sans numéro de format, ce sont celles d'une ancienne version : elles
    /// restent dans sa copie.
    fn par_dessus(&self, en_place: Option<&Value>) -> Result<String, serde_json::Error> {
        let reglages = self.clone().assaini();
        let connues = serde_json::to_value(&reglages)?;
        let mut inconnues = en_place
            .and_then(Value::as_object)
            .filter(|objet| objet.contains_key("format"))
            .cloned()
            .unwrap_or_default();
        inconnues.retain(|cle, _| connues.get(cle).is_none());
        // La trace d'une reprise reste, même dans le fichier d'une ancienne version, repris sur place.
        if en_place.is_some_and(porte_la_trace) {
            inconnues.insert(REPRISE_FAITE.to_owned(), Value::Bool(true));
        }
        serde_json::to_string_pretty(&Contenu {
            reglages: &reglages,
            inconnues,
        })
    }

    /// Lit les réglages, les change, les enregistre, d'un seul tenant : une autre écriture en même temps (une commande
    /// de l'appli et une case cochée dans les Paramètres) attend son tour, au lieu d'écraser le changement de l'autre.
    /// C'est la forme à prendre pour changer un réglage ; `charger` puis `enregistrer` à la suite laisse passer une
    /// écriture entre les deux. Renvoie les réglages tels qu'écrits. `changer` ne doit pas écrire les réglages lui-même
    /// (`enregistrer`, `modifier`) : le verrou n'est pas repris deux fois, l'appel resterait bloqué.
    ///
    /// # Errors
    /// Les mêmes que [`Self::enregistrer`], et un fichier qu'un autre programme tient : `changer` n'est alors pas appelé.
    pub fn modifier(dossier: &Dossier, changer: impl FnOnce(&mut Self)) -> Result<Self, Erreur> {
        let _verrou = Self::verrouiller();
        let mut reglages = Self::relire(dossier)?;
        changer(&mut reglages);
        let reglages = reglages.assaini();
        reglages.enregistrer_sous_verrou(dossier)?;
        Ok(reglages)
    }

    /// Enregistre les réglages que la fenêtre envoie, d'un seul tenant comme [`Self::modifier`]. Avec `avant`, ce qu'elle
    /// avait lu, seuls ses changements s'écrivent : le reste du fichier est gardé. Renvoie les réglages tels qu'écrits.
    ///
    /// # Errors
    /// Les mêmes que [`Self::modifier`].
    #[cfg(feature = "fenetre")]
    pub(crate) fn enregistrer_depuis_la_fenetre(
        self,
        avant: Option<Self>,
        dossier: &Dossier,
    ) -> Result<Self, Erreur> {
        let _verrou = Self::verrouiller();
        let mut reglages = self.assaini();
        if let Some(avant) = avant {
            reglages = Self::fusionner(&avant.assaini(), &reglages, &Self::relire(dossier)?)
                .map_err(|e| Erreur::fichier("préparation de", dossier.reglages(), e.into()))?
                .assaini();
        }
        reglages.enregistrer_sous_verrou(dossier)?;
        Ok(reglages)
    }

    /// Le verrou des écritures de réglages, à tenir pendant tout un « lire, changer, écrire ». Un fil mort en
    /// écrivant ne le bloque pas pour toujours.
    pub(crate) fn verrouiller() -> MutexGuard<'static, ()> {
        VERROU.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Les réglages de l'appli sous sa clé `appli`, dans son propre type. Une valeur qui ne s'y lit pas, même à
    /// l'intérieur d'un objet, prend sa valeur par défaut sans emporter les autres. Il faut pour ça que chaque champ
    /// ait la sienne (`#[serde(default)]` sur la structure) : avec un champ obligatoire, une seule valeur illisible
    /// donne tout `T::default()`. Le fichier est sauvegardé avant qu'une valeur illisible soit remplacée (voir
    /// [`Self::enregistrer`]).
    pub fn de_l_appli<T: DeserializeOwned + Default>(&self) -> T {
        let lire = |objet: &Objet| serde_json::from_value::<T>(Value::Object(objet.clone()));
        if let Ok(lus) = lire(&self.appli) {
            return lus;
        }
        let garde = lisible(&self.appli, &|objet| lire(objet).is_ok()).unwrap_or_default();
        let mut illisibles = ILLISIBLES.lock().unwrap_or_else(PoisonError::into_inner);
        for (cle, valeur) in &self.appli {
            let paire = (cle.clone(), valeur.clone());
            if garde.get(cle) != Some(valeur) && !illisibles.contains(&paire) {
                illisibles.push(paire);
            }
        }
        drop(illisibles);
        lire(&garde).unwrap_or_default()
    }

    /// Remplace les réglages de l'appli. Ils doivent former un objet JSON. Une clé absente de `valeur` disparaît : une
    /// structure garde celles qu'elle ne connaît pas dans un champ `#[serde(flatten)]`.
    ///
    /// # Errors
    /// Le type ne donne pas un objet JSON (un nombre, une liste…).
    pub fn regler_l_appli<T: Serialize>(&mut self, valeur: &T) -> Result<(), String> {
        match serde_json::to_value(valeur) {
            Ok(Value::Object(objet)) => {
                self.appli = objet;
                Ok(())
            }
            Ok(_) => Err("les réglages de l'appli doivent former un objet JSON".to_owned()),
            Err(e) => Err(format!("réglages de l'appli illisibles : {e}")),
        }
    }
}

/// Lu depuis l'interface comme depuis le fichier : champ par champ, un champ illisible (un nombre vidé, par
/// exemple) prend sa valeur par défaut au lieu de faire refuser tout l'enregistrement.
impl<'de> Deserialize<'de> for Reglages {
    fn deserialize<D: Deserializer<'de>>(entree: D) -> Result<Self, D::Error> {
        let valeur = Value::deserialize(entree)?;
        Ok(Self::depuis_valeur(&valeur).reglages)
    }
}

/// La fusion à trois voies de [`Reglages::fusionner`] : ce qui n'a pas bougé entre `avant` et `nouveau` reste tel
/// qu'il est dans `actuel`.
fn fusionner_valeurs(avant: &Value, nouveau: &Value, actuel: &Value) -> Value {
    if nouveau == avant {
        return actuel.clone();
    }
    let (Value::Object(avant), Value::Object(nouveau), Value::Object(actuel)) = (avant, nouveau, actuel)
    else {
        return nouveau.clone();
    };
    let mut fusion = actuel.clone();
    for cle in avant.keys().chain(nouveau.keys()) {
        match (avant.get(cle), nouveau.get(cle)) {
            // Retiré par la fenêtre.
            (Some(_), None) => {
                fusion.remove(cle);
            }
            (Some(a), Some(n)) => {
                if let Some(c) = actuel.get(cle) {
                    fusion.insert(cle.clone(), fusionner_valeurs(a, n, c));
                } else if a != n {
                    fusion.insert(cle.clone(), n.clone());
                }
            }
            // Ajouté par la fenêtre.
            (None, Some(n)) => {
                fusion.insert(cle.clone(), n.clone());
            }
            (None, None) => {}
        }
    }
    Value::Object(fusion)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn des_changements_en_meme_temps_se_gardent_tous() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let (fils, tours) = (8, 10);
        let depart = std::sync::Barrier::new(fils);
        std::thread::scope(|portee| {
            for fil in 0..fils {
                let (dossier, depart) = (&dossier, &depart);
                portee.spawn(move || {
                    depart.wait();
                    for tour in 0..tours {
                        Reglages::modifier(dossier, |r| {
                            r.appli.insert(format!("f{fil}-t{tour}"), Value::from(1));
                        })
                        .unwrap();
                    }
                });
            }
        });
        assert_eq!(Reglages::charger(&dossier).appli.len(), fils * tours);
    }

    /// La trace d'une reprise n'est pas un réglage : aucun enregistrement ne la perd, même de réglages remis à neuf.
    #[test]
    fn un_enregistrement_garde_la_trace_de_la_reprise() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        Reglages::default().enregistrer(&dossier).unwrap();
        assert_eq!(
            fs::read_to_string(dossier.reglages()).unwrap(),
            Reglages::default().vers_json().unwrap(),
            "sans reprise, le fichier ne change pas"
        );
        assert!(!reprise_tracee(&dossier).unwrap());
        tracer_reprise(&dossier).unwrap();
        Reglages::default().enregistrer(&dossier).unwrap();
        assert!(reprise_tracee(&dossier).unwrap());
        Reglages::modifier(&dossier, |r| r.assistant_vu = true).unwrap();
        assert!(reprise_tracee(&dossier).unwrap());
        assert!(Reglages::charger(&dossier).assistant_vu);
    }

    #[test]
    fn tracer_la_reprise_ne_change_rien_d_autre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        // Pas encore de fichier : la trace et le format, sans figer les réglages par défaut.
        tracer_reprise(&dossier).unwrap();
        let lu: Value = serde_json::from_slice(&fs::read(dossier.reglages()).unwrap()).unwrap();
        assert_eq!(lu, serde_json::json!({ "format": 1, "donneesReprises": true }));
        assert!(Reglages::lire(&dossier).intacte);
        // Le fichier d'une ancienne version, repris sur place : ses clés restent.
        fs::write(dossier.reglages(), r#"{ "ReportsMonths": 3 }"#).unwrap();
        tracer_reprise(&dossier).unwrap();
        let lu: Value = serde_json::from_slice(&fs::read(dossier.reglages()).unwrap()).unwrap();
        assert_eq!(
            lu,
            serde_json::json!({ "ReportsMonths": 3, "donneesReprises": true })
        );
        Reglages::default().enregistrer(&dossier).unwrap();
        let lu: Value = serde_json::from_slice(&fs::read(dossier.reglages()).unwrap()).unwrap();
        assert!(porte_la_trace(&lu) && lu.get("ReportsMonths").is_none(), "{lu}");
        fs::remove_file(dossier.journal()).unwrap();
        // Un fichier qui n'est pas un objet JSON n'est pas touché.
        for illisible in ["{ pas du json", "[1, 2]"] {
            fs::write(dossier.reglages(), illisible).unwrap();
            tracer_reprise(&dossier).unwrap();
            assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), illisible);
            assert!(!reprise_tracee(&dossier).unwrap());
        }
        assert!(
            journal::lire(&dossier).is_empty(),
            "ce n'est pas un réglage changé"
        );
    }

    #[test]
    fn le_fond_par_defaut_reste_entre_1_et_12_le_minimum_d_abord() {
        assert!(verifier_fond_par_defaut(3, 6).is_ok());
        assert!(verifier_fond_par_defaut(1, 12).is_ok());
        assert!(verifier_fond_par_defaut(4, 4).is_ok());
        assert!(verifier_fond_par_defaut(0, 5).is_err());
        assert!(verifier_fond_par_defaut(3, 13).is_err());
        assert!(verifier_fond_par_defaut(6, 3).is_err());
    }

    #[test]
    fn un_fichier_absent_donne_les_reglages_par_defaut() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(Reglages::charger(&Dossier::a(temp.path())), Reglages::default());
    }

    #[test]
    fn un_fichier_illisible_donne_les_reglages_par_defaut() {
        assert_eq!(Reglages::depuis_json("{ pas du json"), Reglages::default());
        assert_eq!(Reglages::depuis_json("[]"), Reglages::default());
    }

    #[test]
    fn enregistrer_puis_charger_rend_les_memes_reglages() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let reglages = Reglages {
            fond: ReglagesFond {
                actif: false,
                vitesse: Vitesse::Rapide,
                minimum: 3,
                maximum: 9,
            },
            chercher_mises_a_jour: false,
            ..Reglages::default()
        };
        reglages.enregistrer(&dossier).unwrap();
        assert_eq!(Reglages::charger(&dossier), reglages);
        let ecrit = fs::read_to_string(dossier.reglages()).unwrap();
        assert_eq!(ecrit, reglages.vers_json().unwrap());
    }

    #[test]
    fn le_fichier_garde_les_noms_francais() {
        let texte = Reglages::default().vers_json().unwrap();
        for cle in [
            "\"fond\"",
            "\"actif\"",
            "\"vitesse\": \"normale\"",
            "\"chercherMisesAJour\"",
            "\"format\": 1",
            "\"assistantVu\": false",
            "\"appli\": {}",
        ] {
            assert!(texte.contains(cle), "{cle} absent de {texte}");
        }
    }

    #[test]
    fn les_bornes_du_fond_sont_ramenees_et_remises_dans_l_ordre() {
        let r = Reglages::depuis_json(r#"{ "fond": { "minimum": 40, "maximum": -3 } }"#);
        assert_eq!((r.fond.minimum, r.fond.maximum), (1, 12));
        let r = Reglages::depuis_json(r#"{ "fond": { "minimum": 8, "maximum": 4 } }"#);
        assert_eq!((r.fond.minimum, r.fond.maximum), (4, 8));
    }

    #[test]
    fn une_vitesse_inconnue_donne_normale() {
        for valeur in ["\"turbo\"", "12", "null", "\" RAPIDE \""] {
            let texte = String::from(r#"{ "fond": { "vitesse": "#) + valeur + " } }";
            let r = Reglages::depuis_json(&texte);
            let attendue = if valeur.contains("RAPIDE") {
                Vitesse::Rapide
            } else {
                Vitesse::Normale
            };
            assert_eq!(r.fond.vitesse, attendue, "{valeur}");
        }
    }

    #[test]
    fn un_champ_manquant_prend_sa_valeur_par_defaut() {
        let r = Reglages::depuis_json(r#"{ "chercherMisesAJour": false }"#);
        assert!(!r.chercher_mises_a_jour);
        assert_eq!(r.fond, ReglagesFond::default());
        let r = Reglages::depuis_json(r#"{ "fond": { "actif": false } }"#);
        assert!(r.chercher_mises_a_jour);
    }

    #[test]
    fn un_champ_illisible_n_emporte_pas_les_autres() {
        let lecture = Reglages::lire_json(
            r#"{ "chercherMisesAJour": "non", "fond": { "actif": false, "minimum": "x", "maximum": 9 } }"#,
        );
        assert!(!lecture.intacte);
        assert!(lecture.reglages.chercher_mises_a_jour, "valeur par défaut");
        assert!(!lecture.reglages.fond.actif, "gardé");
        assert_eq!(lecture.reglages.fond.maximum, 9, "gardé");
        assert_eq!(lecture.reglages.fond.minimum, ReglagesFond::default().minimum);
    }

    #[test]
    fn un_fichier_bien_forme_est_intact() {
        let texte = Reglages::default().vers_json().unwrap();
        assert!(Reglages::lire_json(&texte).intacte);
        // Sans numéro de format : un fichier d'avant les formats, intact lui aussi.
        assert!(Reglages::lire_json(r#"{ "chercherMisesAJour": true }"#).intacte);
    }

    #[test]
    fn un_format_plus_recent_n_est_pas_intact() {
        let lecture = Reglages::lire_json(r#"{ "format": 99, "chercherMisesAJour": false }"#);
        assert!(!lecture.intacte);
        assert!(!lecture.reglages.chercher_mises_a_jour);
    }

    #[test]
    fn un_fichier_abime_est_sauvegarde_avant_d_etre_reecrit() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        fs::write(dossier.reglages(), r#"{ "chercherMisesAJour": "oui" }"#).unwrap();
        Reglages::default().enregistrer(&dossier).unwrap();
        let copies: Vec<_> = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with("reglages.json"))
            .collect();
        assert_eq!(copies.len(), 1);
        let garde = fs::read_to_string(copies[0].path()).unwrap();
        assert!(garde.contains("\"oui\""));
        assert!(Reglages::lire(&dossier).intacte);
        // Un fichier intact n'est pas recopié à chaque enregistrement.
        Reglages::default().enregistrer(&dossier).unwrap();
        assert_eq!(sauvegardes::lister(&dossier).len(), 1);
    }

    /// Un fichier sans numéro de format peut être celui d'une ancienne version dont la reprise a été reportée : ses
    /// clés, inconnues du socle, disparaîtraient à la réécriture.
    #[test]
    fn un_fichier_sans_numero_de_format_est_sauvegarde_avant_d_etre_reecrit() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        fs::write(dossier.reglages(), r#"{ "ancienneCle": "à garder" }"#).unwrap();
        Reglages::default().enregistrer(&dossier).unwrap();
        let copies = sauvegardes::lister(&dossier);
        assert_eq!(copies.len(), 1);
        let garde = fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .filter_map(Result::ok)
            .find(|e| e.file_name().to_string_lossy().ends_with("reglages.json"))
            .map(|e| fs::read_to_string(e.path()).unwrap())
            .unwrap();
        assert!(garde.contains("ancienneCle"), "{garde}");
        // Elle reste dans la copie : le nouveau fichier ne traîne pas les clés de l'ancienne version.
        let ecrit = fs::read_to_string(dossier.reglages()).unwrap();
        assert!(!ecrit.contains("ancienneCle"), "{ecrit}");
        // Réécrit, le fichier porte son format : il n'est plus recopié.
        Reglages::default().enregistrer(&dossier).unwrap();
        assert_eq!(sauvegardes::lister(&dossier).len(), 1);
    }

    #[test]
    fn les_reglages_de_l_appli_vont_et_viennent() {
        #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
        struct DeLAppli {
            seuil: u32,
        }
        let mut reglages = Reglages::default();
        assert_eq!(reglages.de_l_appli::<DeLAppli>(), DeLAppli::default());
        reglages.regler_l_appli(&DeLAppli { seuil: 7 }).unwrap();
        let relu = Reglages::depuis_json(&reglages.vers_json().unwrap());
        assert_eq!(relu.de_l_appli::<DeLAppli>(), DeLAppli { seuil: 7 });
        assert!(reglages.regler_l_appli(&3).is_err());
    }

    /// Les réglages d'une appli : chaque champ a sa valeur par défaut, et certains sont rangés dans un objet.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Propres {
        actif: bool,
        #[serde(alias = "ancienneVitesse")]
        vitesse_max: u32,
        exceptions: Vec<String>,
        conservation: Conservation,
        #[serde(flatten)]
        autres: serde_json::Map<String, Value>,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Conservation {
        rapports: u32,
        copies: u32,
    }

    impl Default for Propres {
        fn default() -> Self {
            Self {
                actif: true,
                vitesse_max: 10,
                exceptions: Vec::new(),
                conservation: Conservation::default(),
                autres: serde_json::Map::new(),
            }
        }
    }

    impl Default for Conservation {
        fn default() -> Self {
            Self {
                rapports: 6,
                copies: 12,
            }
        }
    }

    fn avec_l_appli(appli: Value) -> Reglages {
        Reglages {
            appli: serde_json::from_value(appli).unwrap(),
            ..Reglages::default()
        }
    }

    #[test]
    fn une_valeur_illisible_de_l_appli_n_emporte_pas_les_autres() {
        type ParDefaut = fn(&mut Propres);
        let ecrits = serde_json::json!({
            "actif": false,
            "vitesseMax": 3,
            "exceptions": ["exemple.test"],
            "conservation": { "rapports": 1, "copies": 2 },
            "carnet": { "a": 1 }
        });
        let lus: Propres = avec_l_appli(ecrits.clone()).de_l_appli();
        assert_eq!((lus.actif, lus.vitesse_max), (false, 3));
        assert_eq!(
            lus.conservation,
            Conservation {
                rapports: 1,
                copies: 2
            }
        );
        let cas: [(&str, Value, ParDefaut); 5] = [
            ("/actif", "non".into(), |p| p.actif = true),
            ("/vitesseMax", (-1).into(), |p| p.vitesse_max = 10),
            ("/exceptions", vec![1, 2].into(), |p| p.exceptions.clear()),
            ("/conservation", 7.into(), |p| {
                p.conservation = Conservation::default()
            }),
            // Dans un objet aussi, le champ d'à côté reste.
            ("/conservation/rapports", "six".into(), |p| {
                p.conservation.rapports = 6
            }),
        ];
        for (chemin, valeur, par_defaut) in cas {
            let mut abimes = ecrits.clone();
            *abimes.pointer_mut(chemin).unwrap() = valeur;
            let mut attendus = lus.clone();
            par_defaut(&mut attendus);
            assert_eq!(avec_l_appli(abimes).de_l_appli::<Propres>(), attendus, "{chemin}");
        }
        // Le même réglage sous son ancien nom et sous le nouveau : un seul des deux se lit, le reste ne bouge pas.
        let mut doubles = ecrits.clone();
        doubles["ancienneVitesse"] = 4.into();
        let relus: Propres = avec_l_appli(doubles).de_l_appli();
        assert_eq!(
            Propres {
                vitesse_max: 3,
                ..relus
            },
            lus
        );
    }

    #[test]
    fn un_champ_obligatoire_illisible_rend_les_reglages_par_defaut() {
        #[derive(Debug, Default, PartialEq, Deserialize)]
        struct Obligatoires {
            nom: String,
            seuil: u32,
        }
        let lus: Obligatoires =
            avec_l_appli(serde_json::json!({ "nom": "a", "seuil": "douze" })).de_l_appli();
        assert_eq!(lus, Obligatoires::default());
    }

    /// Le contenu des copies de `reglages.json`.
    fn copies(dossier: &Dossier) -> Vec<String> {
        fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with("reglages.json"))
            .map(|e| fs::read_to_string(e.path()).unwrap())
            .collect()
    }

    #[test]
    fn une_valeur_illisible_de_l_appli_est_copiee_avant_d_etre_remplacee() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        fs::write(
            dossier.reglages(),
            r#"{ "format": 1, "appli": { "actif": false, "exceptions": "une-seule.test", "carnet": 1 } }"#,
        )
        .unwrap();
        let regler = |vitesse| {
            Reglages::modifier(&dossier, |reglages| {
                let mut propres: Propres = reglages.de_l_appli();
                propres.vitesse_max = vitesse;
                reglages.regler_l_appli(&propres).unwrap();
            })
            .unwrap()
        };
        // Lue sans être remplacée, elle reste dans le fichier : rien à copier.
        Reglages::modifier(&dossier, |reglages| {
            let _: Propres = reglages.de_l_appli();
            reglages.notifications = false;
        })
        .unwrap();
        assert_eq!(copies(&dossier).len(), 0);

        let ecrits: Propres = regler(5).de_l_appli();
        assert_eq!((ecrits.actif, ecrits.vitesse_max), (false, 5));
        assert_eq!(ecrits.autres["carnet"], 1);
        let gardees = copies(&dossier);
        assert_eq!(gardees.len(), 1);
        assert!(gardees[0].contains("une-seule.test"), "{}", gardees[0]);
        let dites = journal::lire(&dossier)
            .iter()
            .filter(|o| {
                o.bilan
                    .starts_with("reglages.json ne se relisait pas tel quel : copie gardée")
            })
            .count();
        assert_eq!(dites, 1);

        // Remplacée, elle n'est plus copiée à chaque enregistrement.
        regler(6);
        assert_eq!(copies(&dossier).len(), 1);
    }

    /// Un fichier tenu sans partage de lecture se remplace quand même : ce qu'il contient ne doit pas y passer.
    #[cfg(windows)]
    #[test]
    fn un_fichier_tenu_par_un_autre_programme_n_est_pas_reecrit() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let texte = r#"{ "format": 1, "notifications": false }"#;
        fs::write(dossier.reglages(), texte).unwrap();
        // FILE_SHARE_DELETE seul.
        let tenu = fs::OpenOptions::new()
            .read(true)
            .share_mode(4)
            .open(dossier.reglages())
            .unwrap();
        assert!(Reglages::modifier(&dossier, |reglages| reglages.assistant_vu = true).is_err());
        drop(tenu);
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), texte);
    }

    /// Tenu à la lecture, libre à l'écriture : les réglages d'usine passaient par-dessus les vrais, sans copie.
    #[cfg(windows)]
    #[test]
    fn des_reglages_tenus_un_instant_ne_reviennent_pas_a_zero() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let texte = r#"{ "format": 1, "notifications": false }"#;
        fs::write(dossier.reglages(), texte).unwrap();
        let mut tenu = Some(donnees::tenir(&dossier.reglages()).unwrap());
        let change = Reglages::modifier(&dossier, |reglages| {
            drop(tenu.take());
            reglages.assistant_vu = true;
        });
        assert!(change.is_err(), "{change:?}");
        drop(tenu);
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), texte);
    }

    /// La fenêtre envoie ce qu'elle avait lu et ce qu'elle veut : seule la différence s'écrit, et rien si le fichier est
    /// tenu.
    #[cfg(all(windows, feature = "fenetre"))]
    #[test]
    fn la_fenetre_n_ecrit_que_ses_changements_et_rien_sur_un_fichier_tenu() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let texte = r#"{ "format": 1, "notifications": false }"#;
        fs::write(dossier.reglages(), texte).unwrap();
        // Ouverte pendant que le fichier était tenu, elle montre les réglages par défaut.
        let avant = Reglages::default();
        let voulus = Reglages {
            assistant_vu: true,
            ..avant.clone()
        };
        let envoyer = || {
            let (voulus, avant) = (voulus.clone(), avant.clone());
            voulus.enregistrer_depuis_la_fenetre(Some(avant), &dossier)
        };
        let tenu = donnees::tenir(&dossier.reglages()).unwrap();
        assert!(envoyer().is_err());
        drop(tenu);
        assert_eq!(fs::read_to_string(dossier.reglages()).unwrap(), texte);
        let ecrits = envoyer().unwrap();
        assert!(ecrits.assistant_vu && !ecrits.notifications);
        assert_eq!(Reglages::charger(&dossier), ecrits);
    }

    /// Une version plus récente ajoute un réglage sans changer le numéro de format : revenir à celle-ci le garde.
    #[test]
    fn une_cle_que_cette_version_ne_connait_pas_reste_dans_le_fichier() {
        for (format, copiees) in [(1, 0), (99, 1)] {
            let temp = tempfile::tempdir().unwrap();
            let dossier = Dossier::a(temp.path());
            dossier.preparer().unwrap();
            let demain =
                serde_json::json!({ "format": format, "notifications": false, "deDemain": { "a": [1, 2] } });
            fs::write(dossier.reglages(), demain.to_string()).unwrap();
            Reglages::modifier(&dossier, |reglages| reglages.assistant_vu = true).unwrap();
            Reglages::default().enregistrer(&dossier).unwrap();
            let ecrit: Value =
                serde_json::from_str(&fs::read_to_string(dossier.reglages()).unwrap()).unwrap();
            assert_eq!(ecrit["deDemain"], demain["deDemain"], "format {format}");
            assert_eq!(ecrit["format"], FORMAT);
            assert_eq!(
                ecrit["notifications"], true,
                "une clé connue suit les réglages écrits"
            );
            assert_eq!(copies(&dossier).len(), copiees, "format {format}");
            let journal = journal::lire(&dossier);
            assert!(
                !journal.iter().any(|o| o.bilan.contains("deDemain")),
                "{journal:?}"
            );
        }
    }

    #[test]
    fn l_interface_peut_envoyer_un_nombre_vide() {
        let reglages: Reglages =
            serde_json::from_str(r#"{ "fond": { "minimum": null, "maximum": 6 } }"#).unwrap();
        assert_eq!(reglages.fond.minimum, ReglagesFond::default().minimum);
        assert_eq!(reglages.fond.maximum, 6);
    }

    #[test]
    fn le_journal_dit_ce_qui_a_change() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let mut reglages = Reglages::default();
        reglages.enregistrer(&dossier).unwrap();
        reglages.fond.vitesse = Vitesse::Rapide;
        reglages.enregistrer(&dossier).unwrap();
        // Un enregistrement sans changement n'écrit rien de plus.
        reglages.enregistrer(&dossier).unwrap();
        let lignes: Vec<String> = journal::lire(&dossier)
            .into_iter()
            .filter(|o| o.genre == "réglages")
            .map(|o| o.bilan)
            .collect();
        assert_eq!(lignes, ["fond.vitesse : normale → rapide"]);
    }

    /// Sur une installation neuve, `reglages.json` n'existe pas encore : le premier changement compte quand même.
    #[test]
    fn le_premier_reglage_change_va_au_journal() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let reglages = Reglages {
            notifications: false,
            ..Reglages::default()
        };
        reglages.enregistrer(&dossier).unwrap();
        let lignes: Vec<String> = journal::lire(&dossier)
            .into_iter()
            .filter(|o| o.genre == "réglages")
            .map(|o| o.bilan)
            .collect();
        assert_eq!(lignes, ["notifications : true → false"]);
    }

    /// Une reprise ne laisse que sa trace dans un fichier neuf : ce qui y manque se lisait déjà à sa valeur d'usine.
    #[test]
    fn apres_une_reprise_le_journal_ne_dit_que_le_reglage_change() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        tracer_reprise(&dossier).unwrap();
        Reglages::modifier(&dossier, |r| r.notifications = false).unwrap();
        let lignes: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
        assert_eq!(lignes, ["notifications : true → false"]);
    }

    #[test]
    fn la_fusion_ne_garde_que_ce_que_la_fenetre_a_change() {
        let lus = |json: serde_json::Value| -> Reglages { serde_json::from_value(json).unwrap() };
        let avant =
            lus(serde_json::json!({ "appli": { "emplacements": { "modeles": "D:\\a" }, "son": true } }));
        // La fenêtre coupe le son ; l'appli, elle, a enregistré un dossier et un LoRA depuis la lecture.
        let nouveaux =
            lus(serde_json::json!({ "appli": { "emplacements": { "modeles": "D:\\a" }, "son": false } }));
        let actuels = lus(serde_json::json!({
            "appli": { "emplacements": { "modeles": "E:\\b" }, "loras": { "x": 1 }, "son": true }
        }));
        let fusion = Reglages::fusionner(&avant, &nouveaux, &actuels).unwrap();
        assert_eq!(
            serde_json::Value::Object(fusion.appli),
            serde_json::json!({ "emplacements": { "modeles": "E:\\b" }, "loras": { "x": 1 }, "son": false })
        );
    }

    #[test]
    fn la_fusion_suit_les_changements_des_champs_communs_et_les_retraits() {
        let avant = Reglages {
            appli: serde_json::from_value(serde_json::json!({ "a": 1, "b": 2 })).unwrap(),
            ..Reglages::default()
        };
        let mut nouveaux = avant.clone();
        nouveaux.chercher_mises_a_jour = !nouveaux.chercher_mises_a_jour;
        nouveaux.appli.remove("a");
        let mut actuels = avant.clone();
        actuels.notifications = !actuels.notifications;
        actuels.appli.insert("c".to_owned(), serde_json::json!(3));
        let fusion = Reglages::fusionner(&avant, &nouveaux, &actuels).unwrap();
        assert_eq!(fusion.chercher_mises_a_jour, nouveaux.chercher_mises_a_jour);
        assert_eq!(fusion.notifications, actuels.notifications);
        assert_eq!(
            serde_json::Value::Object(fusion.appli),
            serde_json::json!({ "b": 2, "c": 3 })
        );
    }
}

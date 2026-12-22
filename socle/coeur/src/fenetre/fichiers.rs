//! Module « Fichiers et dossiers », côté fenêtre (fonction `fichiers`) : les fenêtres « Ouvrir », « Enregistrer » et
//! « Choisir un dossier » de Windows, le glisser-déposer, les fichiers ouverts depuis l'Explorateur, et les
//! associations de types de fichiers réglées dans les Paramètres.
//!
//! **Chemins accordés** : un chemin choisi par l'utilisateur (fenêtre de Windows, fichier déposé, fichier ouvert par
//! l'Explorateur) est retenu. Une commande de l'appli qui lit ou écrit un fichier de l'utilisateur vérifie d'abord
//! [`accorde`] : l'interface ne peut pas lui faire toucher un fichier que l'utilisateur n'a pas désigné.
//!
//! ```ignore
//! #[tauri::command]
//! fn enregistrer(app: AppHandle, chemin: PathBuf, texte: String) -> Result<(), String> {
//!     if !fichiers::accorde(&app, &chemin) {
//!         return Err("fichier non choisi par l'utilisateur".into());
//!     }
//!     let dossier = &app.state::<Etat>().dossier;
//!     aria_coeur::fichiers::reecrire(dossier, &chemin, texte.as_bytes()).map_err(|e| e.to_string())?;
//!     Ok(())
//! }
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WebviewWindow, Wry, ipc::Invoke};

use super::{Etat, FENETRE};
use crate::ancienne_version::comparable as chemin_reel;
use crate::fichiers::associations::{self, Cles};
use crate::fichiers::{EtatAssociation, TypeFichier, chemins_ouverts, extension_valide};
use crate::installation::nom_exe;
use crate::recents::{self, Liste};
use crate::{identite, journal};

/// Les commandes du module, présentes seulement avec la fonction `fichiers` (voir `liste.rs`).
pub fn commandes() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        choisir_fichiers,
        choisir_dossier,
        choisir_enregistrement,
        fichiers_ouverts,
        lire_associations,
        regler_association,
        lire_recents,
        noter_recent,
        rouvrir_recent,
        vider_recents,
    ]
}

/// La capacité de la fenêtre principale pour ces commandes, ajoutée au lancement avec les autres.
pub const CAPACITE: &str = include_str!("capacite-fichiers.json");

/// L'état du module : les types déclarés par l'appli, les chemins accordés, les fichiers ouverts pas encore lus.
pub struct Fichiers {
    types: &'static [TypeFichier],
    accordes: Mutex<HashSet<PathBuf>>,
    /// Les fichiers ouverts depuis l'Explorateur qui attendent la première lecture de la page ; `None` ensuite : elle
    /// écoute, les suivants s'annoncent.
    ouverts: Mutex<Option<Vec<PathBuf>>>,
    /// L'appli garde une liste de fichiers récents (`Appli::fichiers_recents`).
    recents: bool,
    /// Le nombre de dossiers récents gardés (`Appli::dossiers_recents`) ; 0 : aucune liste.
    dossiers_recents: u32,
}

impl Fichiers {
    /// Les fichiers passés à l'exe au lancement sont accordés et gardés jusqu'à ce que l'interface les lise.
    pub fn new(types: &'static [TypeFichier], arguments: &[String], recents: bool) -> Self {
        let ouverts = chemins_ouverts(arguments);
        Self {
            types: types
                .iter()
                .copied()
                .filter(|t| extension_valide(t.extension))
                .collect::<Vec<_>>()
                .leak(),
            accordes: Mutex::new(ouverts.iter().cloned().collect()),
            ouverts: Mutex::new(Some(ouverts)),
            recents,
            dossiers_recents: 0,
        }
    }

    /// Avec une liste de `nombre` dossiers récents ; 0 : aucune.
    #[must_use]
    pub fn avec_dossiers_recents(mut self, nombre: u32) -> Self {
        self.dossiers_recents = nombre;
        self
    }

    fn accorder(&self, chemins: &[PathBuf]) {
        let mut accordes = self.accordes.lock().unwrap_or_else(PoisonError::into_inner);
        accordes.extend(chemins.iter().cloned());
    }

    /// Accorde les fichiers reçus d'un autre lancement, et renvoie ceux à annoncer : aucun tant que la page n'a pas lu
    /// la liste, où ils l'attendent. Liste et annonce passent par le même verrou : ni perte, ni doublon.
    fn recevoir(&self, chemins: Vec<PathBuf>) -> Vec<PathBuf> {
        self.accorder(&chemins);
        let mut ouverts = self.ouverts.lock().unwrap_or_else(PoisonError::into_inner);
        match ouverts.as_mut() {
            Some(attente) => {
                attente.extend(chemins);
                Vec::new()
            }
            None => chemins,
        }
    }

    /// Les fichiers qui attendaient la page. Dès cette première lecture, les suivants s'annoncent.
    fn lire_ouverts(&self) -> Vec<PathBuf> {
        let mut ouverts = self.ouverts.lock().unwrap_or_else(PoisonError::into_inner);
        ouverts.take().unwrap_or_default()
    }
}

/// L'utilisateur a-t-il désigné ce chemin (fenêtre de Windows, dépôt, ouverture par l'Explorateur) ? Un fichier
/// d'un dossier choisi compte aussi.
pub fn accorde(app: &AppHandle, chemin: &Path) -> bool {
    let Some(fichiers) = app.try_state::<Fichiers>() else {
        return false;
    };
    let accordes = fichiers.accordes.lock().unwrap_or_else(PoisonError::into_inner);
    est_accorde(&accordes, chemin)
}

/// Le chemin est-il sous un chemin accordé ? D'abord tel qu'il est écrit (pas de `..`, un ancêtre accordé), puis sur
/// le disque : une fois les jonctions et les liens suivis, il doit rester sous l'un des chemins accordés qui le
/// couvrent. Une jonction posée dans un dossier choisi ne mène donc pas ailleurs.
fn est_accorde(accordes: &HashSet<PathBuf>, chemin: &Path) -> bool {
    // Pas de `..` : un chemin accordé ne s'élargit pas à son voisin.
    let propre = !chemin
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir));
    if !propre {
        return false;
    }
    // Pas de périphérique de Windows (`CON`, `NUL`, `COM1`…) : ce n'est pas un fichier que l'utilisateur a désigné.
    let peripherique = chemin.components().any(|c| match c {
        std::path::Component::Normal(nom) => nom.to_str().is_some_and(crate::donnees::nom_de_peripherique),
        _ => false,
    });
    if peripherique {
        return false;
    }
    let couvrants: Vec<&Path> = chemin.ancestors().filter(|a| accordes.contains(*a)).collect();
    if couvrants.is_empty() {
        return false;
    }
    let reel = PathBuf::from(chemin_reel(chemin));
    couvrants
        .iter()
        .any(|accorde| reel.starts_with(PathBuf::from(chemin_reel(accorde))))
}

/// Un second lancement avec des fichiers (double-clic dans l'Explorateur, plusieurs documents ouverts ensemble) :
/// accordés, puis annoncés à l'interface, ou gardés pour elle si elle n'est pas encore prête.
pub fn a_la_relance(app: &AppHandle, arguments: &[String]) {
    let Some(fichiers) = app.try_state::<Fichiers>() else {
        return;
    };
    let annonces = fichiers.recevoir(chemins_ouverts(arguments.iter().skip(1)));
    if !annonces.is_empty() {
        let _ = app.emit_to(FENETRE, "fichiers-ouverts", chemins_en_texte(&annonces));
    }
}

/// Branche le glisser-déposer sur la fenêtre principale : les fichiers déposés sont accordés et annoncés à
/// l'interface (`fichiers-deposes`).
pub fn suivre_depots(fenetre: &WebviewWindow) {
    let app = fenetre.app_handle().clone();
    fenetre.on_window_event(move |evenement| {
        if let tauri::WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = evenement {
            if let Some(fichiers) = app.try_state::<Fichiers>() {
                fichiers.accorder(paths);
            }
            let _ = app.emit_to(FENETRE, "fichiers-deposes", chemins_en_texte(paths));
        }
    });
}

/// Retire toutes les associations de l'appli (désinstallation).
///
/// # Errors
/// Le registre qui ne s'écrit pas.
pub fn retirer_associations() -> Result<String, String> {
    match associations::dissocier_tout(&Cles::utilisateur(), identite::identite().nom) {
        Ok(retirees) if retirees.is_empty() => Ok("aucune".to_owned()),
        Ok(retirees) => Ok(format!("retirées : .{}", retirees.join(", ."))),
        Err(e) => Err(format!("pas retirées : {e}")),
    }
}

fn chemins_en_texte(chemins: &[PathBuf]) -> Vec<String> {
    chemins.iter().map(|c| c.display().to_string()).collect()
}

/// Un filtre de la fenêtre de Windows : un nom et ses extensions (sans point).
#[derive(Debug, Clone, Deserialize)]
pub struct Filtre {
    nom: String,
    extensions: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OptionsOuvrir {
    titre: Option<String>,
    filtres: Vec<Filtre>,
    plusieurs: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OptionsEnregistrer {
    titre: Option<String>,
    nom_propose: Option<String>,
    filtres: Vec<Filtre>,
}

/// Les filtres au format de Windows (`Documents` → `*.md;*.txt`), extensions vérifiées.
fn specs(filtres: &[Filtre]) -> Result<Vec<(String, String)>, String> {
    filtres
        .iter()
        .map(|f| {
            if f.extensions.is_empty() {
                return Err(format!("filtre « {} » sans extension", f.nom));
            }
            if let Some(mauvaise) = f.extensions.iter().find(|e| !extension_valide(e)) {
                return Err(format!("extension refusée : « {mauvaise} »"));
            }
            let motif = f
                .extensions
                .iter()
                .map(|e| format!("*.{e}"))
                .collect::<Vec<_>>()
                .join(";");
            Ok((f.nom.clone(), motif))
        })
        .collect()
}

/// La fenêtre principale, propriétaire des fenêtres de Windows (elles restent devant elle).
fn proprietaire(app: &AppHandle) -> Result<isize, String> {
    let fenetre = app
        .get_webview_window(FENETRE)
        .ok_or_else(|| "la fenêtre de l'appli est introuvable".to_owned())?;
    let poignee = fenetre.hwnd().map_err(|e| e.to_string())?;
    Ok(poignee.0 as isize)
}

/// Lance une fenêtre de Windows sur un fil à part (COM y est préparé pour elle seule) et accorde ce qui est choisi.
fn choisir(app: &AppHandle, demande: dialogues::Demande) -> Result<Vec<String>, String> {
    let fil = std::thread::spawn(move || dialogues::montrer(&demande));
    let choisis = fil
        .join()
        .map_err(|_| "la fenêtre de Windows s'est arrêtée".to_owned())??;
    if let Some(fichiers) = app.try_state::<Fichiers>() {
        fichiers.accorder(&choisis);
    }
    Ok(chemins_en_texte(&choisis))
}

/// Un élément d'une liste de récents, pour l'interface : un fichier, ou un dossier.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierRecent {
    /// Le chemin complet.
    chemin: String,
    /// Le nom du fichier ou du dossier seul ; le chemin pour la racine d'un disque.
    nom: String,
    /// Il existe encore : sinon, la liste le montre grisé et il ne se rouvre pas.
    existe: bool,
}

impl FichierRecent {
    fn de(liste: Liste, chemin: &Path) -> Self {
        Self {
            nom: chemin.file_name().map_or_else(
                || chemin.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            ),
            existe: existe(liste, chemin),
            chemin: chemin.display().to_string(),
        }
    }
}

/// Ce chemin mène-t-il encore à ce que garde la liste ? Un fichier n'est pas un dossier, ni l'inverse.
fn existe(liste: Liste, chemin: &Path) -> bool {
    match liste {
        Liste::Fichiers => chemin.is_file(),
        Liste::Dossiers => chemin.is_dir(),
    }
}

/// L'appli garde-t-elle cette liste ? Sinon, ses commandes refusent.
fn recents_declares(app: &AppHandle, liste: Liste) -> Result<(), String> {
    let (declares, quoi) = match (liste, app.try_state::<Fichiers>()) {
        (Liste::Fichiers, fichiers) => (fichiers.is_some_and(|f| f.recents), "fichiers"),
        (Liste::Dossiers, fichiers) => (fichiers.is_some_and(|f| f.dossiers_recents > 0), "dossiers"),
    };
    if declares {
        return Ok(());
    }
    Err(format!("cette appli ne garde pas de {quoi} récents"))
}

/// Met un fichier ouvert en tête des récents. Le chemin doit avoir été désigné par l'utilisateur ([`accorde`]) :
/// l'interface ne peut pas glisser dans la liste un fichier qu'il n'a jamais ouvert. Aussi pour le code Rust de
/// l'appli, après l'ouverture d'un document.
///
/// # Errors
/// Une appli qui ne garde pas de récents, un chemin non accordé, ou l'écriture de la liste.
pub fn noter_fichier_recent(app: &AppHandle, chemin: &Path) -> Result<(), String> {
    noter_dans(app, Liste::Fichiers, chemin)
}

/// Met un dossier ouvert en tête des dossiers récents (`Appli::dossiers_recents`). Lui aussi doit avoir été désigné par
/// l'utilisateur ([`accorde`]) : le rouvrir rend accessible tout ce qu'il contient.
///
/// # Errors
/// Une appli qui ne garde pas de dossiers récents, un chemin non accordé ou qui n'est pas un dossier, ou l'écriture de
/// la liste.
pub fn noter_dossier_recent(app: &AppHandle, chemin: &Path) -> Result<(), String> {
    noter_dans(app, Liste::Dossiers, chemin)
}

fn noter_dans(app: &AppHandle, liste: Liste, chemin: &Path) -> Result<(), String> {
    recents_declares(app, liste)?;
    if !accorde(app, chemin) {
        return Err(match liste {
            Liste::Fichiers => {
                "fichier non choisi par l'utilisateur : il n'entre pas dans les récents".to_owned()
            }
            Liste::Dossiers => {
                "dossier non choisi par l'utilisateur : il n'entre pas dans les récents".to_owned()
            }
        });
    }
    if liste == Liste::Dossiers && !existe(liste, chemin) {
        return Err(format!("ce n'est pas un dossier : {}", chemin.display()));
    }
    let dossier = &app.state::<Etat>().dossier;
    let nombre = match liste {
        Liste::Fichiers => crate::reglages::Reglages::charger(dossier).fichiers_recents,
        Liste::Dossiers => app.state::<Fichiers>().dossiers_recents,
    };
    recents::noter_dans(dossier, liste, chemin, nombre)
        .map_err(|e| format!("liste des récents non écrite : {e}"))
}

/// Une liste de récents, le plus récent d'abord ; rien si l'appli n'en garde pas. Sans `liste`, les fichiers.
///
/// Sur un fil à part : un fichier d'un partage réseau éteint se cherche plusieurs secondes, fenêtre figée sinon.
#[tauri::command(async, rename = "socle_lire_recents")]
pub fn lire_recents(app: AppHandle, liste: Option<Liste>) -> Option<Vec<FichierRecent>> {
    let liste = liste.unwrap_or_default();
    recents_declares(&app, liste).ok()?;
    let chemins = recents::lire_liste(&app.state::<Etat>().dossier, liste);
    Some(
        chemins
            .iter()
            .map(|chemin| FichierRecent::de(liste, chemin))
            .collect(),
    )
}

/// Met un fichier ou un dossier ouvert par l'appli en tête de sa liste (voir [`noter_fichier_recent`] et
/// [`noter_dossier_recent`]). Sans `liste`, les fichiers.
#[tauri::command(rename = "socle_noter_recent")]
pub fn noter_recent(app: AppHandle, chemin: PathBuf, liste: Option<Liste>) -> Result<(), String> {
    noter_dans(&app, liste.unwrap_or_default(), &chemin)
}

/// Rend un élément d'une liste de nouveau accessible, pour que l'appli le rouvre sans repasser par « Ouvrir ». Seul un
/// élément de la liste, qui existe encore, est accordé ; un dossier l'est avec ce qu'il contient.
#[tauri::command(async, rename = "socle_rouvrir_recent")]
pub fn rouvrir_recent(app: AppHandle, chemin: PathBuf, liste: Option<Liste>) -> Result<(), String> {
    let liste = liste.unwrap_or_default();
    recents_declares(&app, liste)?;
    rouvrable(
        &recents::lire_liste(&app.state::<Etat>().dossier, liste),
        liste,
        &chemin,
    )?;
    if let Some(fichiers) = app.try_state::<Fichiers>() {
        fichiers.accorder(std::slice::from_ref(&chemin));
    }
    Ok(())
}

/// Ce chemin peut-il se rouvrir ? Il est dans la liste et mène encore à ce qu'elle garde.
fn rouvrable(gardes: &[PathBuf], liste: Liste, chemin: &Path) -> Result<(), String> {
    let quoi = match liste {
        Liste::Fichiers => "fichier",
        Liste::Dossiers => "dossier",
    };
    if !recents::contient(gardes, chemin) {
        return Err(format!("ce {quoi} n'est pas dans la liste des récents"));
    }
    if !existe(liste, chemin) {
        return Err(format!("le {quoi} n'existe plus : {}", chemin.display()));
    }
    Ok(())
}

/// Vide une liste de récents ; les fichiers et les dossiers eux-mêmes ne bougent pas. Sans `liste`, les fichiers.
#[tauri::command(rename = "socle_vider_recents")]
pub fn vider_recents(app: AppHandle, etat: State<'_, Etat>, liste: Option<Liste>) -> Result<(), String> {
    let liste = liste.unwrap_or_default();
    recents_declares(&app, liste)?;
    recents::vider_liste(&etat.dossier, liste).map_err(|e| format!("liste des récents non vidée : {e}"))?;
    let operation = match liste {
        Liste::Fichiers => "fichiers récents",
        Liste::Dossiers => "dossiers récents",
    };
    journal::consigner(&etat.dossier, operation, "liste vidée");
    Ok(())
}

/// La fenêtre « Ouvrir » de Windows ; une liste vide si l'utilisateur annule.
#[tauri::command(async, rename = "socle_choisir_fichiers")]
pub fn choisir_fichiers(app: AppHandle, options: OptionsOuvrir) -> Result<Vec<String>, String> {
    let demande = dialogues::Demande {
        proprietaire: proprietaire(&app)?,
        genre: dialogues::Genre::Ouvrir {
            plusieurs: options.plusieurs,
        },
        titre: options.titre.unwrap_or_else(|| "Ouvrir".to_owned()),
        filtres: specs(&options.filtres)?,
        nom_propose: None,
    };
    choisir(&app, demande)
}

/// La fenêtre « Choisir un dossier » de Windows ; `None` si l'utilisateur annule.
#[tauri::command(async, rename = "socle_choisir_dossier")]
pub fn choisir_dossier(app: AppHandle, titre: Option<String>) -> Result<Option<String>, String> {
    let demande = dialogues::Demande {
        proprietaire: proprietaire(&app)?,
        genre: dialogues::Genre::Dossier,
        titre: titre.unwrap_or_else(|| "Choisir un dossier".to_owned()),
        filtres: Vec::new(),
        nom_propose: None,
    };
    Ok(choisir(&app, demande)?.into_iter().next())
}

/// La fenêtre « Enregistrer sous » de Windows ; `None` si l'utilisateur annule. Rien n'est écrit : l'appli écrit
/// ensuite par [`crate::fichiers::reecrire`], qui copie d'abord un fichier existant.
#[tauri::command(async, rename = "socle_choisir_enregistrement")]
pub fn choisir_enregistrement(app: AppHandle, options: OptionsEnregistrer) -> Result<Option<String>, String> {
    let demande = dialogues::Demande {
        proprietaire: proprietaire(&app)?,
        genre: dialogues::Genre::Enregistrer,
        titre: options.titre.unwrap_or_else(|| "Enregistrer sous".to_owned()),
        filtres: specs(&options.filtres)?,
        nom_propose: options.nom_propose,
    };
    Ok(choisir(&app, demande)?.into_iter().next())
}

/// Les fichiers ouverts depuis l'Explorateur avant que l'interface soit prête, une seule fois. Elle écoute d'abord
/// `fichiers-ouverts`, puis lit : cette lecture ouvre les annonces.
#[tauri::command(rename = "socle_fichiers_ouverts")]
pub fn fichiers_ouverts(fichiers: State<'_, Fichiers>) -> Vec<String> {
    chemins_en_texte(&fichiers.lire_ouverts())
}

/// Les types de fichiers que l'appli déclare, et leur association.
#[tauri::command(rename = "socle_lire_associations")]
pub fn lire_associations(fichiers: State<'_, Fichiers>) -> Vec<EtatAssociation> {
    associations::etat(&Cles::utilisateur(), identite::identite().nom, fichiers.types)
}

/// Associe ou dissocie un type déclaré, à la demande de l'utilisateur. L'association vise l'exe installé : une
/// appli qui n'est pas installée ne s'associe pas.
#[tauri::command(rename = "socle_regler_association")]
pub fn regler_association(
    etat: State<'_, Etat>,
    fichiers: State<'_, Fichiers>,
    extension: String,
    active: bool,
) -> Result<Vec<EtatAssociation>, String> {
    let type_fichier = fichiers
        .types
        .iter()
        .find(|t| t.extension == extension)
        .ok_or_else(|| format!("« .{extension} » n'est pas un type que l'appli déclare"))?;
    let cles = Cles::utilisateur();
    let nom = identite::identite().nom;
    if active {
        let exe = etat.dossier.programme().join(nom_exe());
        if !exe.is_file() {
            return Err(
                "l'appli n'est pas installée : elle ne peut pas encore s'associer à des fichiers".to_owned(),
            );
        }
        associations::associer(&cles, nom, type_fichier, &exe)
            .map_err(|e| format!("association impossible : {e}"))?;
        journal::consigner(
            &etat.dossier,
            "fichiers",
            &format!(".{extension} associé à l'appli"),
        );
    } else {
        associations::dissocier(&cles, nom, &extension)
            .map_err(|e| format!("dissociation impossible : {e}"))?;
        journal::consigner(
            &etat.dossier,
            "fichiers",
            &format!(".{extension} dissocié de l'appli"),
        );
    }
    Ok(associations::etat(&cles, nom, fichiers.types))
}

/// Les fenêtres de Windows (`IFileOpenDialog`, `IFileSaveDialog`).
mod dialogues {
    use std::path::PathBuf;

    pub enum Genre {
        Ouvrir { plusieurs: bool },
        Dossier,
        Enregistrer,
    }

    pub struct Demande {
        /// La poignée de la fenêtre principale (`HWND`), passée d'un fil à l'autre sous forme de nombre.
        pub proprietaire: isize,
        pub genre: Genre,
        pub titre: String,
        /// Nom affiché et motif (`*.md;*.txt`).
        pub filtres: Vec<(String, String)>,
        pub nom_propose: Option<String>,
    }

    #[cfg(windows)]
    pub fn montrer(demande: &Demande) -> Result<Vec<PathBuf>, String> {
        windows_seul::montrer(demande).map_err(|e| format!("fenêtre de Windows : {e}"))
    }

    #[cfg(not(windows))]
    pub fn montrer(_demande: &Demande) -> Result<Vec<PathBuf>, String> {
        Err("fenêtres de fichiers : Windows seulement".to_owned())
    }

    #[cfg(windows)]
    mod windows_seul {
        use std::path::PathBuf;

        use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        };
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        use windows::Win32::UI::Shell::{
            FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
            FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
            IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
        };
        use windows::core::{HSTRING, PCWSTR};

        use super::{Demande, Genre};

        /// `Show` rend ERROR_CANCELLED quand l'utilisateur ferme la fenêtre sans choisir.
        fn annulee(resultat: windows::core::Result<()>) -> windows::core::Result<bool> {
            match resultat {
                Ok(()) => Ok(false),
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(true),
                Err(e) => Err(e),
            }
        }

        #[allow(unsafe_code)]
        fn chemin_de(element: &IShellItem) -> windows::core::Result<PathBuf> {
            // SAFETY : GetDisplayName rend une chaîne allouée par COM, lue puis libérée une seule fois ici.
            unsafe {
                let texte = element.GetDisplayName(SIGDN_FILESYSPATH)?;
                let chemin = texte.to_string();
                CoTaskMemFree(Some(texte.0 as *const core::ffi::c_void));
                Ok(PathBuf::from(chemin.map_err(|_| {
                    windows::core::Error::from(ERROR_CANCELLED.to_hresult())
                })?))
            }
        }

        #[allow(unsafe_code)]
        pub fn montrer(demande: &Demande) -> windows::core::Result<Vec<PathBuf>> {
            // Les chaînes vivent jusqu'à la fin de la fenêtre : les filtres pointent dessus.
            let textes: Vec<(HSTRING, HSTRING)> = demande
                .filtres
                .iter()
                .map(|(nom, motif)| (HSTRING::from(nom.as_str()), HSTRING::from(motif.as_str())))
                .collect();
            let filtres: Vec<COMDLG_FILTERSPEC> = textes
                .iter()
                .map(|(nom, motif)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(nom.as_ptr()),
                    pszSpec: PCWSTR(motif.as_ptr()),
                })
                .collect();
            let titre = HSTRING::from(demande.titre.as_str());
            let proprietaire = HWND(demande.proprietaire as *mut core::ffi::c_void);
            // SAFETY : COM est préparé puis libéré sur ce fil, lancé pour cette seule fenêtre ; les objets COM sont
            // relâchés avant CoUninitialize, et les chaînes passées restent vivantes pendant tous les appels.
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                let resultat = (|| -> windows::core::Result<Vec<PathBuf>> {
                    if let Genre::Enregistrer = demande.genre {
                        let fenetre: IFileSaveDialog =
                            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                        fenetre.SetOptions(
                            fenetre.GetOptions()?
                                | FOS_FORCEFILESYSTEM
                                | FOS_PATHMUSTEXIST
                                | FOS_OVERWRITEPROMPT,
                        )?;
                        fenetre.SetTitle(&titre)?;
                        if !filtres.is_empty() {
                            fenetre.SetFileTypes(&filtres)?;
                            // L'extension du premier filtre, ajoutée si l'utilisateur n'en tape pas.
                            if let Some(premiere) = demande.filtres[0].1.split(';').next() {
                                fenetre
                                    .SetDefaultExtension(&HSTRING::from(premiere.trim_start_matches("*.")))?;
                            }
                        }
                        if let Some(nom) = &demande.nom_propose {
                            fenetre.SetFileName(&HSTRING::from(nom.as_str()))?;
                        }
                        if annulee(fenetre.Show(Some(proprietaire)))? {
                            return Ok(Vec::new());
                        }
                        return Ok(vec![chemin_de(&fenetre.GetResult()?)?]);
                    }
                    let fenetre: IFileOpenDialog =
                        CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                    let mut options = fenetre.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
                    match demande.genre {
                        Genre::Dossier => options |= FOS_PICKFOLDERS,
                        Genre::Ouvrir { plusieurs } => {
                            options |= FOS_FILEMUSTEXIST;
                            if plusieurs {
                                options |= FOS_ALLOWMULTISELECT;
                            }
                        }
                        Genre::Enregistrer => {}
                    }
                    fenetre.SetOptions(options)?;
                    fenetre.SetTitle(&titre)?;
                    if !filtres.is_empty() {
                        fenetre.SetFileTypes(&filtres)?;
                    }
                    if annulee(fenetre.Show(Some(proprietaire)))? {
                        return Ok(Vec::new());
                    }
                    let elements = fenetre.GetResults()?;
                    (0..elements.GetCount()?)
                        .map(|i| chemin_de(&elements.GetItemAt(i)?))
                        .collect()
                })();
                CoUninitialize();
                resultat
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtre(nom: &str, extensions: &[&str]) -> Filtre {
        Filtre {
            nom: nom.to_owned(),
            extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        }
    }

    #[test]
    fn un_recent_se_rouvre_s_il_est_dans_sa_liste_et_existe_encore() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("note.md");
        std::fs::write(&fichier, "x").unwrap();
        let dossier = temp.path().join("Notes");
        std::fs::create_dir(&dossier).unwrap();
        let disparu = temp.path().join("disparu");
        let gardes = [fichier.clone(), dossier.clone(), disparu.clone()];
        assert_eq!(rouvrable(&gardes, Liste::Fichiers, &fichier), Ok(()));
        assert_eq!(rouvrable(&gardes, Liste::Dossiers, &dossier), Ok(()));
        // Un dossier ne se rouvre pas comme un fichier, ni un fichier comme un dossier : les droits ne sont pas les mêmes.
        assert!(rouvrable(&gardes, Liste::Fichiers, &dossier).is_err());
        assert!(rouvrable(&gardes, Liste::Dossiers, &fichier).is_err());
        assert!(rouvrable(&gardes, Liste::Dossiers, &disparu).is_err());
        // Le dossier parent d'un élément de la liste n'y est pas.
        assert!(rouvrable(&gardes, Liste::Dossiers, temp.path()).is_err());
    }

    #[test]
    fn la_racine_d_un_disque_garde_un_nom() {
        let racine = Path::new(if cfg!(windows) { r"Z:\" } else { "/" });
        let vu = FichierRecent::de(Liste::Dossiers, racine);
        assert_eq!(vu.nom, racine.display().to_string());
    }

    #[test]
    fn les_filtres_se_traduisent() {
        let vus = specs(&[filtre("Documents", &["md", "txt"])]).unwrap();
        assert_eq!(vus, [("Documents".to_owned(), "*.md;*.txt".to_owned())]);
        assert!(specs(&[filtre("Tout", &["*"])]).is_err());
        assert!(specs(&[filtre("Vide", &[])]).is_err());
    }

    fn accordes(chemins: &[&Path]) -> HashSet<PathBuf> {
        chemins.iter().map(|c| c.to_path_buf()).collect()
    }

    /// Sous Windows, `CON`, `NUL`, `COM1`… (avec ou sans extension) sont des périphériques, pas des fichiers : lire
    /// l'un bloque, y écrire jette les données. Aucun n'est accordé, même sous un dossier choisi.
    #[test]
    fn un_nom_de_peripherique_n_est_jamais_accorde() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("Documents");
        std::fs::create_dir(&dossier).unwrap();
        let choisis = accordes(&[&dossier]);
        for nom in ["CON", "nul.txt", "COM1", "lpt3.dat", "aux "] {
            assert!(!est_accorde(&choisis, &dossier.join(nom)), "{nom}");
            assert!(
                !est_accorde(&choisis, &dossier.join(nom).join("fichier.md")),
                "{nom}\\fichier.md"
            );
            assert!(
                !est_accorde(&choisis, &dossier.join("sous").join(nom)),
                "sous\\{nom}"
            );
        }
        for nom in ["console.md", "note.md", "communiqué.txt", "com10"] {
            assert!(est_accorde(&choisis, &dossier.join(nom)), "{nom}");
        }
    }

    #[test]
    fn un_fichier_d_un_dossier_choisi_est_accorde_meme_s_il_n_existe_pas_encore() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("Documents");
        std::fs::create_dir(&dossier).unwrap();
        std::fs::write(dossier.join("note.md"), "x").unwrap();
        let choisis = accordes(&[&dossier]);
        assert!(est_accorde(&choisis, &dossier.join("note.md")));
        assert!(est_accorde(
            &choisis,
            &dossier.join("nouveau").join("brouillon.md")
        ));
        assert!(est_accorde(&choisis, &dossier));
    }

    #[test]
    fn un_chemin_hors_des_choix_ou_avec_des_points_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("Documents");
        std::fs::create_dir(&dossier).unwrap();
        let choisis = accordes(&[&dossier]);
        assert!(!est_accorde(&choisis, &temp.path().join("ailleurs.md")));
        assert!(!est_accorde(&choisis, &dossier.join("..").join("ailleurs.md")));
        assert!(!est_accorde(&HashSet::new(), &dossier.join("note.md")));
    }

    /// Une jonction de Windows, sans droits administrateur (au contraire d'un lien symbolique).
    #[cfg(windows)]
    fn jonction(lien: &Path, cible: &Path) {
        let systeme = std::env::var_os("SystemRoot").unwrap();
        let sortie = std::process::Command::new(Path::new(&systeme).join("System32").join("cmd.exe"))
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(lien)
            .arg(cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "mklink /J : {sortie:?}");
    }

    #[cfg(windows)]
    #[test]
    fn une_jonction_qui_mene_hors_du_dossier_choisi_est_refusee() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("Documents");
        let dehors = temp.path().join("Secret");
        std::fs::create_dir(&dossier).unwrap();
        std::fs::create_dir(&dehors).unwrap();
        std::fs::write(dehors.join("cle.txt"), "x").unwrap();
        jonction(&dossier.join("passage"), &dehors);
        let choisis = accordes(&[&dossier]);
        assert!(!est_accorde(&choisis, &dossier.join("passage").join("cle.txt")));
        assert!(!est_accorde(
            &choisis,
            &dossier.join("passage").join("nouveau.txt")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn un_dossier_choisi_qui_est_lui_meme_une_jonction_reste_utilisable() {
        let temp = tempfile::tempdir().unwrap();
        let vrai = temp.path().join("Vrai");
        std::fs::create_dir(&vrai).unwrap();
        std::fs::write(vrai.join("note.md"), "x").unwrap();
        let raccourci = temp.path().join("Raccourci");
        jonction(&raccourci, &vrai);
        let choisis = accordes(&[&raccourci]);
        assert!(est_accorde(&choisis, &raccourci.join("note.md")));
    }

    /// Trois vrais documents, le premier passé à l'exe au lancement.
    fn lance_avec_trois_documents(dossier: &Path) -> (Fichiers, [PathBuf; 3]) {
        let documents = ["un.md", "deux.md", "trois.md"].map(|nom| dossier.join(nom));
        for document in &documents {
            std::fs::write(document, "x").unwrap();
        }
        let arguments = [documents[0].display().to_string()];
        (Fichiers::new(&[], &arguments, false), documents)
    }

    #[test]
    fn des_documents_ouverts_ensemble_attendent_tous_la_premiere_lecture_de_la_page() {
        let temp = tempfile::tempdir().unwrap();
        let (fichiers, [un, deux, trois]) = lance_avec_trois_documents(temp.path());
        // Les deux autres viennent d'autres lancements, avant que la page n'écoute : rien à annoncer.
        assert_eq!(fichiers.recevoir(vec![deux.clone()]), [] as [PathBuf; 0]);
        assert_eq!(fichiers.recevoir(vec![trois.clone()]), [] as [PathBuf; 0]);
        assert_eq!(fichiers.lire_ouverts(), [un, deux, trois]);
    }

    #[test]
    fn un_document_ouvert_apres_la_premiere_lecture_s_annonce_sans_doublon() {
        let temp = tempfile::tempdir().unwrap();
        let (fichiers, [un, deux, _]) = lance_avec_trois_documents(temp.path());
        assert_eq!(fichiers.lire_ouverts(), [un]);
        assert_eq!(fichiers.recevoir(vec![deux.clone()]), std::slice::from_ref(&deux));
        assert_eq!(fichiers.lire_ouverts(), [] as [PathBuf; 0]);
        let accordes = fichiers.accordes.lock().unwrap();
        assert!(est_accorde(&accordes, &deux));
    }

    #[test]
    fn les_types_mal_declares_sont_ecartes() {
        static TYPES: [TypeFichier; 2] = [
            TypeFichier {
                extension: "md",
                description: "Markdown",
            },
            TypeFichier {
                extension: ".exe",
                description: "Mauvais",
            },
        ];
        let fichiers = Fichiers::new(&TYPES, &[], false);
        assert_eq!(fichiers.types.len(), 1);
    }

    #[test]
    fn le_gestionnaire_suit_la_liste() {
        let source = include_str!("fichiers.rs");
        let debut = source.find("generate_handler![").unwrap() + "generate_handler![".len();
        let fin = debut + source[debut..].find(']').unwrap();
        let mut gestionnaire: Vec<String> = source[debut..fin]
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| format!("socle_{c}"))
            .collect();
        let mut liste = super::super::liste::COMMANDES_FICHIERS.to_vec();
        gestionnaire.sort_unstable();
        liste.sort_unstable();
        assert_eq!(gestionnaire, liste);
    }
}

//! Module « Corbeille » (docs/CONTRAT.md, « Modules en option » ; décision 0023) : envoie des fichiers et des dossiers à la
//! corbeille de Windows, d'où l'utilisateur les remet en place.
//!
//! Windows efface pour de bon, sans rien dire, ce que sa corbeille ne peut pas garder : corbeille coupée, dossier
//! réseau, élément trop gros. Pleine, elle efface aussi ses plus anciens éléments. [`envoyer`] le refuse : elle
//! vérifie avant, et une garde arrête Windows s'il allait effacer quand même. Un élément refusé reste à sa place,
//! entier, et le bilan dit pourquoi.
//!
//! Elle ne demande rien à l'utilisateur : l'appli montre ce qui va partir et attend son accord avant de l'appeler. Seul
//! Windows pose une question, si un fichier s'avère trop gros malgré la vérification.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf, Prefix};

use serde::Serialize;

use crate::{Dossier, donnees, journal};

/// Le genre des lignes de journal de ce module.
const GENRE: &str = "corbeille";

/// Un élément envoyé à la corbeille, et ce qu'il est devenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Envoi {
    /// L'élément, tel que l'utilisateur le lit.
    pub chemin: String,
    #[serde(flatten)]
    pub issue: Issue,
}

/// Ce qu'un élément est devenu. Pour l'interface : `issue` vaut `en-corbeille`, `refuse` (avec sa `raison`) ou `perdu`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "issue", content = "raison", rename_all = "kebab-case")]
pub enum Issue {
    /// Il est dans la corbeille : l'utilisateur peut le remettre en place.
    EnCorbeille,
    /// Il n'a pas bougé, et voici pourquoi, en français.
    Refuse(String),
    /// Il n'est plus à sa place, et Windows ne dit pas l'avoir mis dans la corbeille. Tout est fait pour que cela
    /// n'arrive pas ; si cela arrive, l'appli le dit à l'utilisateur.
    Perdu,
}

const RESEAU: &str = "un dossier réseau n'a pas de corbeille : il serait effacé pour de bon";
const AILLEURS: &str = "il n'est pas sur un disque de ce PC";
const NOM: &str = "l'Explorateur lirait son nom autrement, et viserait un autre élément";
const DEJA: &str = "il est déjà dans la corbeille";
const OUVERT: &str = "il est ouvert dans un autre programme";
const OUVERT_DEDANS: &str = "un élément qu'il contient est ouvert dans un autre programme";
const EN_LIGNE: &str =
    "son contenu est resté en ligne (OneDrive, par exemple) : il ne serait pas gardé sur ce PC";
const TROP_GROS: &str = "il est trop gros pour la corbeille de ce disque : il serait effacé pour de bon";
const PLEINE: &str = "la corbeille de ce disque n'a plus la place de le garder sans effacer d'autres éléments : vide-la \
                      d'abord";

/// Envoie chaque élément à la corbeille de Windows, l'un après l'autre, et rend un bilan par élément, dans le même
/// ordre. Un élément refusé n'arrête pas les suivants. Un dossier part en entier ou pas du tout ; un lien part sans sa
/// cible.
///
/// À appeler hors du fil de la fenêtre : peser un gros dossier prend du temps. Et depuis l'appli, pas depuis son
/// processus élevé : ouvert avec un autre compte, il remplirait la corbeille de ce compte-là. Le journal note combien
/// d'éléments sont partis, jamais lesquels (décision 0022).
pub fn envoyer(dossier: &Dossier, chemins: &[PathBuf]) -> Vec<Envoi> {
    envoyer_vers(dossier, chemins, &mut systeme::Explorateur::default())
}

/// Ce que la corbeille d'un disque peut garder, en octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    /// En tout : un élément plus gros est effacé aussitôt.
    capacite: u64,
    /// Ce qui y tient encore sans qu'elle efface ses plus anciens éléments.
    libre: u64,
}

/// La corbeille de Windows, ou son imitation dans les tests.
trait Corbeille {
    /// Ce que peut garder la corbeille du disque où se trouve `chemin`.
    fn place(&mut self, chemin: &Path) -> Result<Place, String>;

    /// Y met l'élément, qui pèse `poids` octets. Une erreur veut dire qu'il n'y est pas.
    fn deposer(&mut self, chemin: &Path, poids: u64) -> Result<(), String>;
}

fn envoyer_vers(dossier: &Dossier, chemins: &[PathBuf], corbeille: &mut impl Corbeille) -> Vec<Envoi> {
    let envois: Vec<Envoi> = chemins
        .iter()
        .map(|chemin| Envoi {
            chemin: donnees::chemin_lisible(chemin),
            issue: envoyer_un(chemin, corbeille),
        })
        .collect();
    if !envois.is_empty() {
        journal::consigner(dossier, GENRE, &bilan(&envois));
    }
    envois
}

fn envoyer_un(chemin: &Path, corbeille: &mut impl Corbeille) -> Issue {
    let Pret { chemin, poids, tenu } = match verifier(chemin, corbeille) {
        Ok(pret) => pret,
        Err(raison) => return Issue::Refuse(raison),
    };
    let depose = corbeille.deposer(&chemin, poids);
    // Lâché avant de regarder : un fichier effacé garde son nom tant qu'il est tenu.
    drop(tenu);
    match depose {
        Ok(()) => Issue::EnCorbeille,
        Err(_) if absent(&chemin) => Issue::Perdu,
        Err(raison) => Issue::Refuse(raison),
    }
}

/// La ligne du journal : des nombres, aucun nom.
fn bilan(envois: &[Envoi]) -> String {
    let compter = |voulue: fn(&Issue) -> bool| envois.iter().filter(|envoi| voulue(&envoi.issue)).count();
    let mut bilan = match compter(|issue| *issue == Issue::EnCorbeille) {
        0 => "aucun élément envoyé à la corbeille".to_owned(),
        1 => "un élément envoyé à la corbeille".to_owned(),
        n => format!("{n} éléments envoyés à la corbeille"),
    };
    for (nombre, quoi) in [
        (
            compter(|issue| matches!(issue, Issue::Refuse(_))),
            "resté(s) à leur place",
        ),
        (compter(|issue| *issue == Issue::Perdu), "effacé(s) par Windows"),
    ] {
        if nombre > 0 {
            bilan = format!("{bilan}, {nombre} {quoi}");
        }
    }
    bilan
}

/// Un élément que la corbeille peut garder.
struct Pret {
    /// Son vrai chemin, tel que l'Explorateur le lira.
    chemin: PathBuf,
    poids: u64,
    /// Un fichier est tenu ouvert jusqu'à son départ : personne n'y écrit, il ne devient pas trop gros entre-temps.
    tenu: Option<fs::File>,
}

/// Vérifie avant de toucher à rien.
fn verifier(chemin: &Path, corbeille: &mut impl Corbeille) -> Result<Pret, String> {
    let chemin = chemin_reel(chemin)?;
    let infos = fs::symlink_metadata(&chemin).map_err(|e| illisible(&e))?;
    let place = corbeille.place(&chemin)?;
    let tenu = if infos.is_file() {
        Some(tenir(&chemin).map_err(|e| illisible(&e))?)
    } else {
        None
    };
    let poids = poids(&chemin, place.capacite)?;
    if poids >= place.capacite {
        return Err(TROP_GROS.to_owned());
    }
    if poids >= place.libre {
        return Err(PLEINE.to_owned());
    }
    Ok(Pret { chemin, poids, tenu })
}

/// Le vrai chemin de l'élément, sans le `\\?\` que l'Explorateur ne lit pas : ses dossiers suivis jusqu'au disque qui
/// les porte (lien, lecteur réseau, lecteur `subst`), l'élément lui-même jamais.
fn chemin_reel(chemin: &Path) -> Result<PathBuf, String> {
    if !chemin.is_absolute() {
        return Err("son chemin n'est pas complet".to_owned());
    }
    let Some(dossier) = chemin.parent() else {
        return Err("un disque entier ne va pas à la corbeille".to_owned());
    };
    if dans_la_corbeille(chemin) {
        return Err(DEJA.to_owned());
    }
    // Vérifié avant d'être ajouté au dossier : « D:b » le remplacerait.
    let nom = chemin
        .file_name()
        .filter(|nom| nom_sur(nom))
        .ok_or_else(|| NOM.to_owned())?;
    let entier = fs::canonicalize(dossier).map_err(|e| illisible(&e))?.join(nom);
    if dans_la_corbeille(&entier) {
        return Err(DEJA.to_owned());
    }
    let mut morceaux = entier.components();
    let mut reel = match morceaux.next() {
        Some(Component::Prefix(prefixe)) => match prefixe.kind() {
            Prefix::Disk(lettre) | Prefix::VerbatimDisk(lettre) => {
                PathBuf::from(format!("{}:\\", char::from(lettre)))
            }
            Prefix::UNC(..) | Prefix::VerbatimUNC(..) => return Err(RESEAU.to_owned()),
            _ => return Err(AILLEURS.to_owned()),
        },
        _ => return Err(AILLEURS.to_owned()),
    };
    for morceau in morceaux {
        match morceau {
            Component::RootDir => {}
            Component::Normal(nom) if nom_sur(nom) => reel.push(nom),
            _ => return Err(NOM.to_owned()),
        }
    }
    Ok(reel)
}

fn dans_la_corbeille(chemin: &Path) -> bool {
    chemin
        .components()
        .any(|morceau| morceau.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"))
}

/// L'Explorateur lit-il ce nom comme il est écrit ? Il retire les espaces et les points de la fin, prend `NUL` pour un
/// périphérique et `a:b` pour un flux de `a` : un autre élément partirait.
fn nom_sur(nom: &OsStr) -> bool {
    let nom = nom.to_string_lossy();
    !nom.ends_with([' ', '.'])
        && !nom.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !donnees::nom_de_peripherique(&nom)
}

/// Le poids d'un élément, en octets, compté comme le fait la corbeille : le contenu des fichiers, sans suivre les liens.
/// S'arrête dès que `limite` est atteinte.
fn poids(chemin: &Path, limite: u64) -> Result<u64, String> {
    let mut total = 0u64;
    let mut a_peser = vec![chemin.to_path_buf()];
    while let Some(suivant) = a_peser.pop() {
        let infos = fs::symlink_metadata(&suivant).map_err(|e| illisible(&e))?;
        if en_ligne(&infos) {
            return Err(EN_LIGNE.to_owned());
        }
        if infos.is_dir() {
            for entree in fs::read_dir(&suivant).map_err(|e| illisible(&e))? {
                a_peser.push(entree.map_err(|e| illisible(&e))?.path());
            }
        } else {
            total = total.saturating_add(infos.len());
        }
        if total >= limite {
            break;
        }
    }
    Ok(total)
}

/// Un service comme OneDrive n'en garde-t-il que le nom sur ce PC ? Supprimé, il l'est en ligne, et la corbeille de
/// Windows ne reçoit rien.
#[cfg(windows)]
fn en_ligne(infos: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    };
    let marques =
        FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
    infos.file_attributes() & marques.0 != 0
}

#[cfg(not(windows))]
fn en_ligne(_infos: &fs::Metadata) -> bool {
    false
}

/// Ouvre un fichier en lecture en laissant les autres le lire ou le déplacer, pas y écrire.
fn tenir(chemin: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
        options.share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0);
    }
    options.open(chemin)
}

fn absent(chemin: &Path) -> bool {
    fs::symlink_metadata(chemin).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// Pourquoi un élément ne se lit pas.
fn illisible(e: &io::Error) -> String {
    /// `ERROR_SHARING_VIOLATION`, de Windows.
    const TENU_AILLEURS: i32 = 32;
    match e.kind() {
        ErrorKind::NotFound => "il n'est plus là".to_owned(),
        _ if e.raw_os_error() == Some(TENU_AILLEURS) => OUVERT.to_owned(),
        _ => format!("il ne se lit pas : {e}"),
    }
}

/// Hors de Windows, pas de corbeille : tout est refusé.
#[cfg(not(windows))]
mod systeme {
    use std::path::Path;

    use super::{Corbeille, Place};

    const AUCUNE: &str = "la corbeille n'existe que sous Windows";

    #[derive(Default)]
    pub struct Explorateur;

    impl Corbeille for Explorateur {
        fn place(&mut self, _chemin: &Path) -> Result<Place, String> {
            Err(AUCUNE.to_owned())
        }

        fn deposer(&mut self, _chemin: &Path, _poids: u64) -> Result<(), String> {
            Err(AUCUNE.to_owned())
        }
    }
}

/// Ce que la corbeille demande à Windows.
#[cfg(windows)]
mod systeme {
    use std::collections::HashMap;
    use std::fs;
    use std::io;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use windows::Win32::Foundation::{E_ACCESSDENIED, E_UNEXPECTED};
    use windows::Win32::Storage::FileSystem::{GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        COPYENGINE_E_ACCESS_DENIED_DEST, COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_CANCELLED,
        COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
        COPYENGINE_E_RECYCLE_UNKNOWN_ERROR, COPYENGINE_E_REQUIRES_ELEVATION,
        COPYENGINE_E_SHARING_VIOLATION_DEST, COPYENGINE_E_SHARING_VIOLATION_SRC, COPYENGINE_E_USER_CANCELLED,
        FILEOPERATION_FLAGS, FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS, FOF_NO_UI, FOF_WANTNUKEWARNING,
        FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation, IFileOperationProgressSink,
        IShellItem, SHCreateItemFromParsingName, SHQUERYRBINFO, SHQueryRecycleBinW,
    };
    use windows::core::{HRESULT, HSTRING, PCWSTR};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use super::{Corbeille, Place};
    use garde::{Garde, Vu};

    pub const EXPLORATEUR: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer";
    pub const STRATEGIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";

    pub const COUPEE: &str = "la corbeille de ce disque est coupée : il serait effacé pour de bon";
    pub const LIMITEE: &str =
        "une stratégie de ce PC limite la corbeille : il pourrait être effacé pour de bon";
    const INCONNUE: &str = "Windows ne dit pas ce que la corbeille de ce disque peut garder (clé USB, carte mémoire) : \
                            il pourrait être effacé pour de bon";
    pub const DEFINITIF: &str =
        "la corbeille de Windows ne peut pas le garder : il serait effacé pour de bon";

    /// La corbeille de Windows, pour un lot d'éléments.
    #[derive(Default)]
    pub struct Explorateur {
        /// Ce que contient la corbeille de chaque disque : lu une fois par lot, puis compté. La relire à chaque élément
        /// prendrait de plus en plus de temps.
        occupees: HashMap<String, u64>,
    }

    impl Corbeille for Explorateur {
        /// La taille de la corbeille est un réglage de l'Explorateur, propre à l'utilisateur et au disque. Absent ou
        /// illisible, c'est un refus.
        fn place(&mut self, chemin: &Path) -> Result<Place, String> {
            permise_par_les_strategies()?;
            let inconnue = || INCONNUE.to_owned();
            let volume = Volume::de(chemin).map_err(|_| inconnue())?;
            let occupee = match self.occupees.get(&volume.identifiant) {
                Some(occupee) => *occupee,
                None => {
                    let occupee = volume.occupee().map_err(|_| inconnue())?;
                    self.occupees.insert(volume.identifiant.clone(), occupee);
                    occupee
                }
            };
            let reglages = volume.reglages().map_err(|_| inconnue())?;
            if reglages
                .get_value::<u32, _>("NukeOnDelete")
                .is_ok_and(|coupee| coupee != 0)
            {
                return Err(COUPEE.to_owned());
            }
            let mo: u32 = reglages.get_value("MaxCapacity").map_err(|_| inconnue())?;
            let capacite = u64::from(mo) * 1024 * 1024;
            Ok(Place {
                capacite,
                libre: capacite.saturating_sub(occupee),
            })
        }

        fn deposer(&mut self, chemin: &Path, poids: u64) -> Result<(), String> {
            deposer(chemin)?;
            if let Some(occupee) = Volume::de(chemin)
                .ok()
                .and_then(|volume| self.occupees.get_mut(&volume.identifiant))
            {
                *occupee = occupee.saturating_add(poids);
            }
            Ok(())
        }
    }

    /// Une stratégie d'entreprise peut couper la corbeille, ou en fixer la taille : rien ne dit alors quand Windows
    /// l'applique, et c'est un refus.
    fn permise_par_les_strategies() -> Result<(), String> {
        for racine in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let Ok(strategies) = RegKey::predef(racine).open_subkey(STRATEGIES) else {
                continue;
            };
            match strategies.get_value::<u32, _>("NoRecycleFiles") {
                Ok(0) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                _ => return Err(COUPEE.to_owned()),
            }
            if strategies.get_raw_value("RecycleBinSize").is_ok() {
                return Err(LIMITEE.to_owned());
            }
        }
        Ok(())
    }

    /// Le disque d'un élément.
    pub struct Volume {
        /// Son dossier racine (`C:\`), en texte pour Windows, zéro final compris.
        racine: Vec<u16>,
        /// Son identifiant, `{…}`.
        pub identifiant: String,
    }

    impl Volume {
        #[allow(unsafe_code)]
        pub fn de(chemin: &Path) -> windows::core::Result<Self> {
            let chemin = HSTRING::from(chemin);
            let mut racine = vec![0u16; chemin.len().max(260) + 2];
            // `\\?\Volume{…}\` et son zéro final tiennent en 50 caractères.
            let mut nom = [0u16; 64];
            // SAFETY : les deux tampons et le texte vivent pendant les appels, qui reçoivent la taille des tampons ; le
            // premier appel réussi laisse un texte fini par un zéro dans `racine`, que le second lit.
            unsafe {
                GetVolumePathNameW(&chemin, &mut racine)?;
                GetVolumeNameForVolumeMountPointW(PCWSTR(racine.as_ptr()), &mut nom)?;
            }
            let nom = String::from_utf16_lossy(&nom);
            let identifiant = nom
                .find('{')
                .and_then(|debut| nom.get(debut..=nom.find('}')?))
                .ok_or(E_UNEXPECTED)?
                .to_owned();
            Ok(Self { racine, identifiant })
        }

        /// Les réglages de sa corbeille, pour cet utilisateur.
        fn reglages(&self) -> io::Result<RegKey> {
            RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(format!(r"{EXPLORATEUR}\BitBucket\Volume\{}", self.identifiant))
        }

        /// Ce que contient sa corbeille, en octets. Windows en écrit alors les réglages, si elle n'a encore jamais servi.
        #[allow(unsafe_code)]
        pub fn occupee(&self) -> windows::core::Result<u64> {
            let mut infos = SHQUERYRBINFO {
                cbSize: u32::try_from(size_of::<SHQUERYRBINFO>()).unwrap_or_default(),
                ..Default::default()
            };
            avec_com(|| {
                // SAFETY : la racine finit par un zéro et vit pendant l'appel, comme la structure, qui porte sa taille.
                unsafe { SHQueryRecycleBinW(PCWSTR(self.racine.as_ptr()), &raw mut infos) }
            })?;
            u64::try_from(infos.i64Size).map_err(|_| E_UNEXPECTED.into())
        }
    }

    /// Joue `geste` sur un fil à part, qui prépare COM pour lui seul : celui de l'appelant l'est peut-être autrement.
    #[allow(unsafe_code)]
    fn avec_com(geste: impl FnOnce() -> windows::core::Result<()> + Send) -> windows::core::Result<()> {
        std::thread::scope(|fils| {
            fils.spawn(|| {
                // SAFETY : COM est préparé puis libéré sur ce fil, qui ne sert qu'à ça ; `geste` relâche ses objets COM
                // avant de rendre la main.
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
                let rendu = geste();
                // SAFETY : même fil, après le CoInitializeEx réussi, une seule fois.
                unsafe { CoUninitialize() };
                rendu
            })
            .join()
        })
        .unwrap_or_else(|_| Err(E_UNEXPECTED.into()))
    }

    /// Met l'élément dans la corbeille. Une erreur veut dire que Windows ne l'y a pas mis.
    fn deposer(chemin: &Path) -> Result<(), String> {
        let vu = Arc::new(Vu::default());
        let drapeaux = drapeaux(chemin);
        let chemin = HSTRING::from(chemin);
        let rendu = avec_com(|| supprimer(&chemin, drapeaux, &vu));
        if vu.en_corbeille.load(Ordering::SeqCst) {
            return Ok(());
        }
        if vu.arrete.load(Ordering::SeqCst) {
            return Err(DEFINITIF.to_owned());
        }
        Err(motif(match vu.code.load(Ordering::SeqCst) {
            0 => rendu.err().map_or(HRESULT(0), |e| e.code()),
            code => HRESULT(code),
        }))
    }

    /// Vers la corbeille, sans fenêtre, et tout s'arrête à la première erreur. Une page web part sans son dossier d'images.
    const DRAPEAUX: FILEOPERATION_FLAGS = FILEOPERATION_FLAGS(
        FOF_NO_UI.0
            | FOF_ALLOWUNDO.0
            | FOFX_RECYCLEONDELETE.0
            | FOFX_EARLYFAILURE.0
            | FOF_NO_CONNECTED_ELEMENTS.0,
    );

    /// La garde ne voit pas qu'un fichier seul est trop gros : Windows pose alors sa question avant de l'effacer. Pour un
    /// dossier, il la poserait avant la garde, qui l'arrête de toute façon : elle n'est pas demandée.
    fn drapeaux(chemin: &Path) -> FILEOPERATION_FLAGS {
        if fs::symlink_metadata(chemin).is_ok_and(|infos| infos.is_file()) {
            DRAPEAUX | FOF_WANTNUKEWARNING
        } else {
            DRAPEAUX
        }
    }

    /// Une opération par élément : une erreur arrête tout ce qui la suit dans la même.
    #[allow(unsafe_code)]
    fn supprimer(chemin: &HSTRING, drapeaux: FILEOPERATION_FLAGS, vu: &Arc<Vu>) -> windows::core::Result<()> {
        let garde: IFileOperationProgressSink = Garde { vu: Arc::clone(vu) }.into();
        // SAFETY : COM est préparé sur ce fil par `avec_com` ; le texte vit pendant l'appel qui le lit ; les objets COM
        // sont relâchés à la fin de cette fonction, avant que COM ne le soit.
        unsafe {
            let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            operation.SetOperationFlags(drapeaux)?;
            let element: IShellItem = SHCreateItemFromParsingName(chemin, None::<&IBindCtx>)?;
            operation.DeleteItem(&element, &garde)?;
            operation.PerformOperations()
        }
    }

    /// Pourquoi Windows a refusé.
    fn motif(code: HRESULT) -> String {
        /// `ERROR_SHARING_VIOLATION`, vu par COM.
        const TENU_AILLEURS: HRESULT = HRESULT(0x8007_0020_u32.cast_signed());
        match code {
            COPYENGINE_E_SHARING_VIOLATION_SRC | TENU_AILLEURS => super::OUVERT.to_owned(),
            // Un dossier, dont un fichier est ouvert.
            COPYENGINE_E_SHARING_VIOLATION_DEST => super::OUVERT_DEDANS.to_owned(),
            COPYENGINE_E_ACCESS_DENIED_SRC
            | COPYENGINE_E_ACCESS_DENIED_DEST
            | COPYENGINE_E_REQUIRES_ELEVATION
            | E_ACCESSDENIED => "Windows en refuse l'accès".to_owned(),
            COPYENGINE_E_RECYCLE_BIN_NOT_FOUND
            | COPYENGINE_E_RECYCLE_FORCE_NUKE
            | COPYENGINE_E_RECYCLE_PATH_TOO_LONG
            | COPYENGINE_E_RECYCLE_SIZE_TOO_BIG
            | COPYENGINE_E_RECYCLE_UNKNOWN_ERROR => DEFINITIF.to_owned(),
            // « Non » à la question de Windows.
            HRESULT(0) | COPYENGINE_E_USER_CANCELLED | COPYENGINE_E_CANCELLED => {
                "Windows ne l'a pas déplacé".to_owned()
            }
            HRESULT(code) => format!("Windows l'a refusé (code 0x{code:08X})"),
        }
    }

    /// La garde, à part : `#[implement]` écrit à côté d'elle du code `unsafe`, que son module autorise pour elle seule.
    mod garde {
        #![allow(unsafe_code)]

        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

        use windows::Win32::Foundation::E_ABORT;
        use windows::Win32::UI::Shell::{
            IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
            TSF_DELETE_RECYCLE_IF_POSSIBLE,
        };
        use windows::core::{HRESULT, PCWSTR, Ref, implement};

        /// Ce que Windows a dit pendant l'envoi.
        #[derive(Default)]
        pub struct Vu {
            /// L'élément a été présenté à la garde.
            commence: AtomicBool,
            /// La garde a arrêté Windows : il allait effacer, ou vider un dossier élément par élément.
            pub arrete: AtomicBool,
            /// L'élément est arrivé dans la corbeille.
            pub en_corbeille: AtomicBool,
            /// Le code rendu pour lui ; 0 s'il n'y en a pas eu.
            pub code: AtomicI32,
        }

        /// La garde : Windows lui présente l'élément avant de le supprimer, et s'arrête si elle répond par une erreur.
        #[implement(IFileOperationProgressSink)]
        pub struct Garde {
            pub vu: Arc<Vu>,
        }

        /// Présent quand l'élément va à la corbeille, absent quand il va être effacé.
        pub const VERS_LA_CORBEILLE: u32 = TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned();

        type Reponse = windows::core::Result<()>;

        impl IFileOperationProgressSink_Impl for Garde_Impl {
            fn PreDeleteItem(&self, drapeaux: u32, _: Ref<IShellItem>) -> Reponse {
                // Un dossier gardé en entier n'est présenté qu'une fois : un second élément veut dire que Windows le vide.
                let suivant = self.vu.commence.swap(true, Ordering::SeqCst);
                if suivant || drapeaux & VERS_LA_CORBEILLE == 0 {
                    self.vu.arrete.store(true, Ordering::SeqCst);
                    return Err(E_ABORT.into());
                }
                Ok(())
            }

            fn PostDeleteItem(
                &self,
                _: u32,
                _: Ref<IShellItem>,
                code: HRESULT,
                arrive: Ref<IShellItem>,
            ) -> Reponse {
                if arrive.is_some() {
                    self.vu.en_corbeille.store(true, Ordering::SeqCst);
                } else if code.is_err() {
                    self.vu.code.store(code.0, Ordering::SeqCst);
                }
                Ok(())
            }

            fn StartOperations(&self) -> Reponse {
                Ok(())
            }

            fn FinishOperations(&self, _: HRESULT) -> Reponse {
                Ok(())
            }

            // Rien d'autre qu'une suppression n'est demandé.
            fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Reponse {
                Err(E_ABORT.into())
            }

            fn PostRenameItem(
                &self,
                _: u32,
                _: Ref<IShellItem>,
                _: &PCWSTR,
                _: HRESULT,
                _: Ref<IShellItem>,
            ) -> Reponse {
                Ok(())
            }

            fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Reponse {
                Err(E_ABORT.into())
            }

            fn PostMoveItem(
                &self,
                _: u32,
                _: Ref<IShellItem>,
                _: Ref<IShellItem>,
                _: &PCWSTR,
                _: HRESULT,
                _: Ref<IShellItem>,
            ) -> Reponse {
                Ok(())
            }

            fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Reponse {
                Err(E_ABORT.into())
            }

            fn PostCopyItem(
                &self,
                _: u32,
                _: Ref<IShellItem>,
                _: Ref<IShellItem>,
                _: &PCWSTR,
                _: HRESULT,
                _: Ref<IShellItem>,
            ) -> Reponse {
                Ok(())
            }

            fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Reponse {
                Err(E_ABORT.into())
            }

            fn PostNewItem(
                &self,
                _: u32,
                _: Ref<IShellItem>,
                _: &PCWSTR,
                _: &PCWSTR,
                _: u32,
                _: HRESULT,
                _: Ref<IShellItem>,
            ) -> Reponse {
                Ok(())
            }

            fn UpdateProgress(&self, _: u32, _: u32) -> Reponse {
                Ok(())
            }

            fn ResetTimer(&self) -> Reponse {
                Ok(())
            }

            fn PauseTimer(&self) -> Reponse {
                Ok(())
            }

            fn ResumeTimer(&self) -> Reponse {
                Ok(())
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::garde::VERS_LA_CORBEILLE;
        use super::*;

        #[allow(unsafe_code)]
        fn presenter(garde: &IFileOperationProgressSink, drapeaux: u32) -> bool {
            // SAFETY : la garde est un objet COM de ce fil ; elle ne lit pas l'élément, absent ici.
            unsafe { garde.PreDeleteItem(drapeaux, None::<&IShellItem>) }.is_ok()
        }

        #[test]
        fn la_garde_arrete_un_effacement_definitif() {
            let vu = Arc::new(Vu::default());
            let garde: IFileOperationProgressSink = Garde { vu: Arc::clone(&vu) }.into();
            assert!(!presenter(&garde, 0));
            assert!(vu.arrete.load(Ordering::SeqCst));
        }

        #[test]
        fn la_garde_laisse_partir_un_seul_element() {
            let vu = Arc::new(Vu::default());
            let garde: IFileOperationProgressSink = Garde { vu: Arc::clone(&vu) }.into();
            assert!(presenter(&garde, VERS_LA_CORBEILLE));
            assert!(!vu.arrete.load(Ordering::SeqCst));
            // Le contenu d'un dossier, présenté un par un : il partirait en morceaux.
            assert!(!presenter(&garde, VERS_LA_CORBEILLE));
            assert!(vu.arrete.load(Ordering::SeqCst));
        }

        #[test]
        fn un_refus_de_windows_se_dit_en_francais() {
            assert_eq!(motif(COPYENGINE_E_SHARING_VIOLATION_SRC), super::super::OUVERT);
            assert_eq!(motif(COPYENGINE_E_RECYCLE_SIZE_TOO_BIG), DEFINITIF);
            assert_eq!(
                motif(COPYENGINE_E_SHARING_VIOLATION_DEST),
                super::super::OUVERT_DEDANS
            );
            assert_eq!(motif(E_ACCESSDENIED), "Windows en refuse l'accès");
            assert_eq!(motif(E_UNEXPECTED), "Windows l'a refusé (code 0x8000FFFF)");
            assert_eq!(motif(HRESULT(0)), "Windows ne l'a pas déplacé");
        }

        #[test]
        fn windows_ne_demande_que_pour_un_fichier() {
            let temp = tempfile::tempdir().unwrap();
            let fichier = temp.path().join("notes.txt");
            fs::write(&fichier, "contenu").unwrap();
            let demande = |chemin: &Path| drapeaux(chemin).contains(FOF_WANTNUKEWARNING);
            assert!(demande(&fichier));
            assert!(!demande(temp.path()));
            assert!(drapeaux(&fichier).contains(FOF_NO_UI) && drapeaux(temp.path()).contains(FOF_ALLOWUNDO));
        }

        #[test]
        fn un_disque_a_son_identifiant() {
            let temp = tempfile::tempdir().unwrap();
            let volume = Volume::de(&temp.path().join("absent.txt")).unwrap();
            assert!(
                volume.identifiant.starts_with('{') && volume.identifiant.ends_with('}'),
                "{}",
                volume.identifiant
            );
            assert!(volume.racine.contains(&0));
        }
    }
}

/// Contre la vraie corbeille, dans Windows Sandbox seulement.
#[cfg(test)]
#[cfg(windows)]
mod au_bac;

#[cfg(test)]
#[cfg(windows)]
mod tests {
    use std::io::Write;
    use std::process::Command;

    use super::*;

    /// Une corbeille d'essai : un dossier à côté.
    struct Imitation {
        dossier: PathBuf,
        place: Result<Place, String>,
        /// Ce qu'elle fait d'un élément.
        geste: Geste,
    }

    #[derive(Clone, Copy)]
    enum Geste {
        Garder,
        Effacer,
        Refuser,
    }

    impl Imitation {
        fn de(capacite: u64) -> Self {
            Self {
                dossier: PathBuf::new(),
                place: Ok(Place {
                    capacite,
                    libre: capacite,
                }),
                geste: Geste::Refuser,
            }
        }
    }

    impl Corbeille for Imitation {
        fn place(&mut self, _: &Path) -> Result<Place, String> {
            self.place.clone()
        }

        fn deposer(&mut self, chemin: &Path, poids: u64) -> Result<(), String> {
            match self.geste {
                Geste::Garder => {
                    fs::rename(chemin, self.dossier.join(chemin.file_name().unwrap())).unwrap();
                    if let Ok(place) = &mut self.place {
                        place.libre -= poids;
                    }
                    Ok(())
                }
                Geste::Effacer => {
                    fs::remove_file(chemin).unwrap();
                    Err("rien dans la corbeille".to_owned())
                }
                Geste::Refuser => Err("refusé par Windows".to_owned()),
            }
        }
    }

    const LARGE: u64 = 1024 * 1024;

    fn refus(chemin: impl AsRef<Path>) -> String {
        match verifier(chemin.as_ref(), &mut Imitation::de(LARGE)) {
            Ok(pret) => panic!("{} aurait dû être refusé", pret.chemin.display()),
            Err(raison) => raison,
        }
    }

    #[test]
    fn un_chemin_qui_viserait_autre_chose_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let exact = fs::canonicalize(temp.path()).unwrap();
        assert!(refus("notes.txt").contains("complet"));
        assert!(refus(r"C:notes.txt").contains("complet"));
        assert!(refus(r"C:\").contains("disque entier"));
        assert_eq!(refus(temp.path().join("sous").join("..")), NOM);
        // Un nom que seul un chemin `\\?\` sait écrire : sans lui, « notes. » devient « notes ».
        fs::write(temp.path().join("notes"), "à garder").unwrap();
        fs::write(exact.join("notes."), "autre").unwrap();
        assert_eq!(refus(exact.join("notes.")), NOM);
        for nom in ["fin ", "nul.txt", "notes:flux", "D:notes", "*.txt"] {
            assert_eq!(refus(format!(r"{}\{nom}", exact.display())), NOM, "{nom}");
        }
        assert_eq!(refus(r"C:\$Recycle.Bin\S-1-5-18\$RABCDEF.txt"), DEJA);
        assert!(refus(temp.path().join("absent.txt")).contains("plus là"));
        assert!(temp.path().join("notes").exists());
    }

    #[test]
    fn un_element_trop_gros_ou_une_place_inconnue_se_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("notes.txt");
        fs::write(&fichier, "dix octets").unwrap();
        let juger = |capacite, libre| {
            let mut corbeille = Imitation::de(0);
            corbeille.place = Ok(Place { capacite, libre });
            verifier(&fichier, &mut corbeille).map(|pret| pret.poids)
        };
        assert_eq!(juger(0, 0), Err(TROP_GROS.to_owned()));
        assert_eq!(juger(10, 10), Err(TROP_GROS.to_owned()));
        assert_eq!(juger(11, 10), Err(PLEINE.to_owned()));
        assert_eq!(juger(11, 11), Ok(10));
        let mut corbeille = Imitation::de(LARGE);
        corbeille.place = Err("place inconnue".to_owned());
        assert_eq!(
            envoyer_un(&fichier, &mut corbeille),
            Issue::Refuse("place inconnue".to_owned())
        );
        // Un dossier pèse ce qu'il contient, à tous les niveaux.
        let profond = temp.path().join("dossier").join("dessous");
        fs::create_dir_all(&profond).unwrap();
        fs::write(profond.join("a"), "six oc").unwrap();
        fs::write(profond.join("b"), "sept oc").unwrap();
        assert_eq!(poids(&temp.path().join("dossier"), LARGE).unwrap(), 13);
        assert!(poids(&temp.path().join("dossier"), 5).unwrap() >= 5);
    }

    #[test]
    fn un_fichier_reste_en_ligne_se_refuse_seul_ou_dans_un_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let sac = temp.path().join("sac");
        fs::create_dir(&sac).unwrap();
        let fichier = sac.join("photo.jpg");
        fs::write(&fichier, "contenu").unwrap();
        assert!(verifier(&sac, &mut Imitation::de(LARGE)).is_ok());
        // La marque que posent OneDrive et les autres sur un fichier dont ils ne gardent que le nom.
        let fait = Command::new("attrib").arg("+o").arg(&fichier).output().unwrap();
        assert!(fait.status.success(), "{fait:?}");
        assert_eq!(refus(&fichier), EN_LIGNE);
        assert_eq!(refus(&sac), EN_LIGNE);
    }

    #[test]
    fn un_lien_ne_pese_pas_sa_cible_et_ses_dossiers_sont_suivis() {
        let temp = tempfile::tempdir().unwrap();
        let cible = temp.path().join("cible");
        fs::create_dir(&cible).unwrap();
        fs::write(cible.join("gros"), [0u8; 4096]).unwrap();
        let lien = temp.path().join("lien");
        let fait = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&lien)
            .arg(&cible)
            .output()
            .unwrap();
        assert!(fait.status.success(), "{fait:?}");
        assert!(poids(&lien, LARGE).unwrap() < 4096);
        // L'élément n'est pas suivi : c'est le lien qui partirait.
        let nom = |chemin: &Path| chemin_reel(chemin).unwrap().file_name().unwrap().to_owned();
        assert_eq!(nom(&lien), "lien");
        // Un élément atteint par un lien est pris à son vrai chemin, celui dont la corbeille compte.
        let reel = chemin_reel(&lien.join("gros")).unwrap();
        assert!(reel.ends_with(r"cible\gros"), "{}", reel.display());
        assert!(!reel.display().to_string().starts_with(r"\\?\"));
    }

    #[test]
    fn un_fichier_tenu_ne_grossit_plus_mais_peut_partir() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("notes.txt");
        fs::write(&fichier, "dix octets").unwrap();
        let pret = verifier(&fichier, &mut Imitation::de(LARGE)).unwrap();
        assert!(pret.tenu.is_some());
        assert!(fs::File::options().append(true).open(&fichier).is_err());
        let ailleurs = temp.path().join("ailleurs.txt");
        fs::rename(&fichier, &ailleurs).unwrap();
        drop(pret);
        // À l'inverse, un fichier où un autre programme écrit ne part pas.
        let mut ecrit = fs::File::options().append(true).open(&ailleurs).unwrap();
        ecrit.write_all(b" de plus").unwrap();
        assert_eq!(refus(&ailleurs), OUVERT);
    }

    #[test]
    fn un_refus_ne_touche_a_rien_et_le_journal_ne_nomme_rien() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        assert!(envoyer(&dossier, &[]).is_empty());
        assert!(journal::lire(&dossier).is_empty());
        let absent = temp.path().join("absent-secret.txt");
        let envois = envoyer(&dossier, &[PathBuf::from("relatif-secret.txt"), absent.clone()]);
        assert_eq!(
            envois
                .iter()
                .map(|envoi| envoi.chemin.as_str())
                .collect::<Vec<_>>(),
            ["relatif-secret.txt", &absent.display().to_string()]
        );
        assert!(envois.iter().all(|envoi| matches!(envoi.issue, Issue::Refuse(_))));
        let lignes: Vec<String> = journal::lire(&dossier)
            .into_iter()
            .map(|o| format!("{} : {}", o.genre, o.bilan))
            .collect();
        assert_eq!(
            lignes,
            ["corbeille : aucun élément envoyé à la corbeille, 2 resté(s) à leur place"]
        );
    }

    #[test]
    fn un_lot_ne_chasse_pas_ses_premiers_elements() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        let mut corbeille = Imitation::de(100);
        corbeille.geste = Geste::Garder;
        corbeille.dossier = temp.path().join("corbeille");
        fs::create_dir(&corbeille.dossier).unwrap();
        let chemins = ["un", "deux", "trois"].map(|nom| temp.path().join(nom));
        for (chemin, taille) in chemins.iter().zip([60, 60, 30]) {
            fs::write(chemin, vec![0u8; taille]).unwrap();
        }
        let issues: Vec<Issue> = envoyer_vers(&dossier, &chemins, &mut corbeille)
            .into_iter()
            .map(|envoi| envoi.issue)
            .collect();
        assert_eq!(
            issues,
            [
                Issue::EnCorbeille,
                Issue::Refuse(PLEINE.to_owned()),
                Issue::EnCorbeille
            ]
        );
        assert!(absent(&chemins[0]) && chemins[1].exists() && absent(&chemins[2]));
        let derniere = journal::lire(&dossier).pop().unwrap();
        assert_eq!(
            derniere.bilan,
            "2 éléments envoyés à la corbeille, 1 resté(s) à leur place"
        );
    }

    #[test]
    fn un_element_efface_malgre_tout_se_dit_perdu() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("notes.txt");
        fs::write(&fichier, "contenu").unwrap();
        let mut corbeille = Imitation::de(LARGE);
        assert_eq!(
            envoyer_un(&fichier, &mut corbeille),
            Issue::Refuse("refusé par Windows".to_owned())
        );
        assert!(fichier.exists());
        corbeille.geste = Geste::Effacer;
        assert_eq!(envoyer_un(&fichier, &mut corbeille), Issue::Perdu);
    }

    #[test]
    fn le_bilan_compte_et_l_interface_lit_chaque_issue() {
        let envoi = |issue| Envoi {
            chemin: r"C:\a".to_owned(),
            issue,
        };
        let envois = [
            envoi(Issue::EnCorbeille),
            envoi(Issue::Refuse("il est ouvert".to_owned())),
            envoi(Issue::Perdu),
        ];
        assert_eq!(
            bilan(&envois),
            "un élément envoyé à la corbeille, 1 resté(s) à leur place, 1 effacé(s) par Windows"
        );
        assert_eq!(
            bilan(&[envoi(Issue::EnCorbeille), envoi(Issue::EnCorbeille)]),
            "2 éléments envoyés à la corbeille"
        );
        assert_eq!(
            serde_json::to_value(&envois).unwrap(),
            serde_json::json!([
                { "chemin": r"C:\a", "issue": "en-corbeille" },
                { "chemin": r"C:\a", "issue": "refuse", "raison": "il est ouvert" },
                { "chemin": r"C:\a", "issue": "perdu" },
            ])
        );
    }
}

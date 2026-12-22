//! Le dossier commun à la famille, `%USERPROFILE%\.Aria` (décision 0009) : `modeles\` pour les modèles,
//! `moteurs\<moteur>\<version>\` pour les moteurs locaux, et `usage.json`, le registre de qui utilise quoi. Ni
//! réglage, ni secret, ni donnée personnelle.
//!
//! L'utilisateur peut le placer sur un autre disque, une fois, pour toute la famille : `%USERPROFILE%\.Aria\ailleurs.txt`
//! donne alors son nouvel emplacement. Une seule appli écrit à la fois, sous un verrou court
//! ([`Commun::verrouiller`]) ; la lecture reste libre. Un moteur, long à installer, a son propre verrou (module
//! `moteurs`).

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::donnees::lire_avec_patience;

/// Le nom du dossier commun, dans le profil de l'utilisateur.
pub const NOM: &str = ".Aria";

/// Le fichier qui dit où le dossier commun a été déplacé.
pub const AILLEURS: &str = "ailleurs.txt";

/// Le verrou d'écriture.
const VERROU: &str = "verrou";

/// Un verrou plus vieux que ça, et que personne ne tient ouvert, est abandonné : il est repris. Un socle plus ancien
/// crée ce fichier puis le ferme : rien d'autre que son âge ne dit s'il travaille encore.
const VERROU_ABANDONNE: Duration = Duration::from_secs(60 * 60);

/// Le temps laissé à une autre appli pour rendre un verrou. Une écriture dure quelques millisecondes.
const ATTENTE: Duration = Duration::from_secs(3);

/// Le sommeil entre deux essais.
const PAUSE: Duration = Duration::from_millis(20);

/// Le dossier commun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commun {
    racine: PathBuf,
    /// Le temps d'attente d'un verrou pris : [`ATTENTE`], raccourci par les tests.
    attente: Duration,
}

impl Commun {
    /// Le dossier commun de l'utilisateur, déplacé ou non.
    ///
    /// # Errors
    /// Ni `USERPROFILE` ni `HOME`.
    pub fn du_profil() -> Result<Self, String> {
        let profil = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .ok_or_else(|| {
                "le dossier de l'utilisateur est introuvable (ni USERPROFILE ni HOME)".to_owned()
            })?;
        Ok(Self::depuis(&PathBuf::from(profil).join(NOM)))
    }

    /// Le dossier commun d'origine `origine`, ou celui vers lequel il a été déplacé.
    pub fn depuis(origine: &Path) -> Self {
        let deplace = lire_avec_patience(&origine.join(AILLEURS), thread::sleep)
            .ok()
            .flatten()
            .and_then(|octets| String::from_utf8(octets).ok())
            .map(|texte| PathBuf::from(texte.trim()))
            .filter(|chemin| chemin.is_absolute());
        Self::a(deplace.unwrap_or_else(|| origine.to_path_buf()))
    }

    /// Un dossier commun à cet endroit précis (tests).
    pub fn a(racine: impl Into<PathBuf>) -> Self {
        Self {
            racine: racine.into(),
            attente: ATTENTE,
        }
    }

    /// Le même dossier, avec une autre attente d'un verrou pris (tests).
    #[cfg(test)]
    pub(crate) fn attendre_au_plus(mut self, attente: Duration) -> Self {
        self.attente = attente;
        self
    }

    pub fn racine(&self) -> &Path {
        &self.racine
    }

    /// Les modèles, partagés par toutes les applis.
    pub fn modeles(&self) -> PathBuf {
        self.racine.join("modeles")
    }

    /// Les moteurs locaux, une version par dossier : `moteurs\<moteur>\<version>\`.
    pub fn moteurs(&self) -> PathBuf {
        self.racine.join("moteurs")
    }

    /// Le registre : quelle appli utilise quel moteur et quel modèle.
    pub fn registre(&self) -> PathBuf {
        self.racine.join("usage.json")
    }

    /// Les déclarations de mémoire vidéo (module « partage de la carte graphique »).
    pub fn carte_graphique(&self) -> PathBuf {
        self.racine.join("carte-graphique.json")
    }

    /// Prend le verrou d'écriture, en laissant quelques secondes à une autre appli pour le rendre, ou dit laquelle le
    /// tient. Il est rendu quand le [`Verrou`] est lâché, ou quand le processus s'arrête, même tué.
    ///
    /// Un verrou court : le temps de relire un fichier, de le changer et de l'écrire. Jamais pendant un
    /// téléchargement, une décompression ou un essai : aucune autre appli n'écrirait pendant ce temps.
    ///
    /// Le fil qui le tient déjà au nom de `appli` le reprend aussitôt au lieu de s'attendre lui-même (déclarer un
    /// modèle pendant qu'on le range) ; il est rendu avec le dernier des deux.
    ///
    /// # Errors
    /// Une autre appli écrit toujours après cette attente, ou le dossier ne s'écrit pas.
    pub fn verrouiller(&self, appli: &str) -> Result<Verrou, String> {
        let chemin = self.racine.join(VERROU);
        if let Some(verrou) = deja_tenu(&chemin, appli) {
            return Ok(verrou);
        }
        let verrou = self.prendre(&self.racine, appli, VERROU_ABANDONNE, |par| {
            format!("le dossier commun est en cours d'écriture par {par} : réessaie dans un moment")
        })?;
        TENUS.with_borrow_mut(|tenus| {
            tenus.retain(|tenu| tenu.strong_count() > 0);
            tenus.push(Arc::downgrade(&verrou.0));
        });
        Ok(verrou)
    }

    /// Prend un verrou de même type dans un sous-dossier, pour un travail long qui ne gêne que lui : l'installation d'un
    /// moteur. `refus` dit à l'utilisateur quelle appli le tient.
    ///
    /// Aucun socle plus ancien ne le connaît, et ce socle le tient ouvert : un fichier que Windows laisse effacer est le
    /// reste d'une coupure de courant, repris aussitôt.
    #[cfg(feature = "moteur")]
    pub(crate) fn verrouiller_dossier(
        &self,
        dossier: &Path,
        appli: &str,
        refus: impl FnOnce(&str) -> String,
    ) -> Result<Verrou, String> {
        // Hors de Windows (tests), rien ne tient le fichier : la règle du dossier commun vaut.
        let abandon = if cfg!(windows) {
            Duration::ZERO
        } else {
            VERROU_ABANDONNE
        };
        self.prendre(dossier, appli, abandon, refus)
    }

    /// Prend le verrou de `dossier`. Un fichier que personne ne tient ouvert est repris à partir de l'âge `abandon`.
    fn prendre(
        &self,
        dossier: &Path,
        appli: &str,
        abandon: Duration,
        refus: impl FnOnce(&str) -> String,
    ) -> Result<Verrou, String> {
        fs::create_dir_all(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
        let chemin = dossier.join(VERROU);
        let limite = Instant::now() + self.attente;
        let erreur = loop {
            match creer(&chemin) {
                Ok(fichier) => {
                    let tenu = Tenu {
                        chemin: chemin.clone(),
                        appli: appli.to_owned(),
                        fichier,
                    };
                    // Le nom s'écrit par ce descripteur : le fichier ne s'ouvre plus en écriture par ailleurs.
                    (&tenu.fichier)
                        .write_all(appli.as_bytes())
                        .map_err(|e| format!("{} : {e}", chemin.display()))?;
                    return Ok(Verrou(Arc::new(tenu)));
                }
                Err(e) if !est_pris(&e) => return Err(format!("{} : {e}", chemin.display())),
                // Repris : l'essai suivant le crée. Tenu par un processus vivant, il ne s'efface pas.
                Err(_) if age(&chemin).is_some_and(|a| a >= abandon) && fs::remove_file(&chemin).is_ok() => {}
                Err(e) if Instant::now() >= limite => break e,
                Err(_) => thread::sleep(PAUSE),
            }
        };
        // L'accès est refusé alors qu'il n'y a pas de verrou : c'est le dossier.
        if erreur.kind() == ErrorKind::PermissionDenied && fs::symlink_metadata(&chemin).is_err() {
            return Err(format!(
                "{} ne s'écrit pas, vérifie ses droits : {erreur}",
                dossier.display()
            ));
        }
        let nom = fs::read_to_string(&chemin).unwrap_or_default();
        Err(refus(match nom.trim() {
            "" => "une autre appli",
            nom => nom,
        }))
    }

    /// Place le dossier commun sur un autre disque, une seule fois pour toute la famille : son contenu est copié vers
    /// `vers`, puis `ailleurs.txt` y renvoie. L'ancien contenu n'est pas supprimé : c'est un geste de l'utilisateur.
    ///
    /// # Errors
    /// Déjà déplacé, `vers` n'est pas un dossier vide et absolu, ou la copie échoue (rien ne renvoie alors ailleurs).
    pub fn deplacer(origine: &Path, vers: &Path) -> Result<Self, String> {
        if origine.join(AILLEURS).exists() {
            return Err("le dossier commun a déjà été déplacé : il ne se déplace qu'une fois".to_owned());
        }
        if !vers.is_absolute() {
            return Err("le nouvel emplacement doit être un chemin complet".to_owned());
        }
        if vers.exists() && fs::read_dir(vers).map_err(|e| e.to_string())?.next().is_some() {
            return Err(format!("{} n'est pas vide", vers.display()));
        }
        if origine.is_dir() {
            copier(origine, vers).map_err(|e| format!("copie vers {} : {e}", vers.display()))?;
        } else {
            fs::create_dir_all(vers).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(origine).map_err(|e| e.to_string())?;
        crate::donnees::ecrire_entier(&origine.join(AILLEURS), vers.display().to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        Ok(Self::a(vers))
    }
}

/// Copie un dossier et tout ce qu'il contient, sauf le verrou.
fn copier(de: &Path, vers: &Path) -> io::Result<()> {
    fs::create_dir_all(vers)?;
    for entree in fs::read_dir(de)? {
        let entree = entree?;
        if entree.file_name() == VERROU {
            continue;
        }
        let cible = vers.join(entree.file_name());
        let genre = entree.file_type()?;
        if genre.is_dir() {
            copier(&entree.path(), &cible)?;
        } else if genre.is_file() {
            fs::copy(entree.path(), &cible)?;
        }
    }
    Ok(())
}

/// Un verrou d'écriture, rendu à la fin de sa portée.
#[derive(Debug)]
pub struct Verrou(Arc<Tenu>);

/// Le fichier d'un verrou, ouvert tant qu'il est tenu.
#[derive(Debug)]
struct Tenu {
    chemin: PathBuf,
    appli: String,
    fichier: File,
}

/// Hors de Windows (tests), le fichier ne part pas de lui-même.
#[cfg(not(windows))]
impl Drop for Tenu {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.chemin);
    }
}

thread_local! {
    /// Les verrous du dossier commun pris par ce fil : [`Commun::verrouiller`] les lui rend.
    static TENUS: RefCell<Vec<Weak<Tenu>>> = const { RefCell::new(Vec::new()) };
}

/// Le verrou `chemin`, si ce fil le tient déjà au nom de `appli`.
fn deja_tenu(chemin: &Path, appli: &str) -> Option<Verrou> {
    TENUS.with_borrow(|tenus| {
        tenus
            .iter()
            .filter_map(Weak::upgrade)
            .find(|tenu| tenu.chemin == chemin && tenu.appli == appli)
            .map(Verrou)
    })
}

/// Crée le fichier d'un verrou. Sous Windows, tant qu'il reste ouvert, les autres le lisent mais ne l'écrivent, ne le
/// renomment ni ne l'effacent, même par un socle plus ancien ; et Windows l'efface à sa fermeture, même quand le
/// processus est tué.
fn creer(chemin: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;

        use windows::Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ};

        options
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0);
    }
    options.open(chemin)
}

/// Ce refus de créer le fichier dit-il que le verrou est pris ? Il existe déjà, un autre le tient, ou il vient d'être
/// rendu et un lecteur (un antivirus) en retarde la suppression : Windows refuse alors l'accès.
fn est_pris(e: &io::Error) -> bool {
    /// `ERROR_SHARING_VIOLATION`.
    const PARTAGE_REFUSE: i32 = 32;
    matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::PermissionDenied)
        || e.raw_os_error() == Some(PARTAGE_REFUSE)
}

/// L'âge d'un fichier, zéro si sa date est dans le futur ; rien s'il ne se lit pas.
fn age(chemin: &Path) -> Option<Duration> {
    let date = fs::metadata(chemin).and_then(|m| m.modified()).ok()?;
    Some(SystemTime::now().duration_since(date).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une attente courte : dans ces tests, un verrou pris le reste.
    const COURTE: Duration = Duration::from_millis(200);

    const CINQ_MINUTES: Duration = Duration::from_secs(5 * 60);

    fn verrou_de(commun: &Commun) -> PathBuf {
        commun.racine().join(VERROU)
    }

    /// Recule la date du verrou, même tenu par un autre.
    fn vieillir(commun: &Commun, age: Duration) {
        let mut options = OpenOptions::new();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES : les dates seules, que Windows laisse changer sur un fichier tenu ouvert.
            options.access_mode(0x100);
        }
        #[cfg(not(windows))]
        options.write(true);
        let fichier = options.open(verrou_de(commun)).unwrap();
        fichier.set_modified(SystemTime::now() - age).unwrap();
    }

    /// Le verrou tel que le prend une appli au socle 2.19 ou plus ancien : un fichier créé, puis fermé.
    fn ancien_verrouiller(commun: &Commun, appli: &str) -> Result<(), String> {
        let chemin = verrou_de(commun);
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&chemin) {
                Ok(_) => return fs::write(&chemin, appli).map_err(|e| e.to_string()),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let age = fs::metadata(&chemin)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|date| SystemTime::now().duration_since(date).ok());
                    if age.is_some_and(|age| age > VERROU_ABANDONNE) {
                        let _ = fs::remove_file(&chemin);
                        continue;
                    }
                    return Err(fs::read_to_string(&chemin).unwrap_or_default());
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("pas pris".to_owned())
    }

    #[test]
    fn un_seul_ecrivain_a_la_fois() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let verrou = commun.verrouiller("Aria-Studio").unwrap();
        let refus = commun.verrouiller("Aria-MD").unwrap_err();
        assert!(refus.contains("Aria-Studio"), "{refus}");
        drop(verrou);
        commun.verrouiller("Aria-MD").unwrap();
    }

    #[test]
    fn un_verrou_vite_rendu_s_attend() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let verrou = commun.verrouiller("Aria-Studio").unwrap();
        let autre = commun.clone();
        let attend = thread::spawn(move || autre.verrouiller("Aria-MD").map(drop));
        thread::sleep(Duration::from_millis(200));
        drop(verrou);
        assert_eq!(attend.join().unwrap(), Ok(()));
    }

    #[cfg(windows)]
    #[test]
    fn un_tenant_vivant_garde_son_verrou_meme_apres_une_heure() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let verrou = commun.verrouiller("Aria-Studio").unwrap();
        vieillir(&commun, VERROU_ABANDONNE + CINQ_MINUTES);
        let refus = commun.verrouiller("Aria-MD").map(drop).unwrap_err();
        assert!(refus.contains("Aria-Studio"), "{refus}");
        assert!(ancien_verrouiller(&commun, "Aria-Ancienne").is_err());
        assert_eq!(fs::read_to_string(verrou_de(&commun)).unwrap(), "Aria-Studio");
        drop(verrou);
        ancien_verrouiller(&commun, "Aria-Ancienne").unwrap();
    }

    #[test]
    fn un_verrou_que_personne_ne_tient_est_repris_apres_une_heure_pas_avant() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        ancien_verrouiller(&commun, "Aria-Ancienne").unwrap();
        vieillir(&commun, VERROU_ABANDONNE - CINQ_MINUTES);
        let refus = commun.verrouiller("Aria-MD").map(drop).unwrap_err();
        assert!(refus.contains("Aria-Ancienne"), "{refus}");
        vieillir(&commun, VERROU_ABANDONNE + CINQ_MINUTES);
        let _verrou = commun.verrouiller("Aria-MD").unwrap();
        assert_eq!(fs::read_to_string(verrou_de(&commun)).unwrap(), "Aria-MD");
    }

    #[cfg(windows)]
    #[test]
    fn un_ancien_tenant_ne_supprime_pas_le_verrou_d_un_autre() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        ancien_verrouiller(&commun, "Aria-Ancienne").unwrap();
        vieillir(&commun, VERROU_ABANDONNE + CINQ_MINUTES);
        let _verrou = commun.verrouiller("Aria-MD").unwrap();
        // L'ancienne appli finit enfin son travail : son socle efface le fichier sans regarder à qui il est.
        assert!(fs::remove_file(verrou_de(&commun)).is_err());
        assert_eq!(fs::read_to_string(verrou_de(&commun)).unwrap(), "Aria-MD");
    }

    /// Le test se relance lui-même, dans un dossier où il se reconnaît comme l'enfant : il y prend le verrou et ne le
    /// rend jamais, son père le tue.
    #[cfg(windows)]
    #[test]
    fn un_processus_tue_rend_son_verrou_aussitot() {
        const MOI: &str = "commun::tests::un_processus_tue_rend_son_verrou_aussitot";
        let de_l_enfant = Path::new("dossier-commun-de-l-enfant");
        if de_l_enfant.is_dir() {
            let _verrou = Commun::a(de_l_enfant).verrouiller("Aria-Enfant").unwrap();
            thread::sleep(Duration::from_secs(60));
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(de_l_enfant);
        fs::create_dir(&racine).unwrap();
        let commun = Commun::a(racine).attendre_au_plus(COURTE);
        let mut enfant = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", MOI])
            .current_dir(temp.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let limite = Instant::now() + Duration::from_secs(20);
        let mut tenant = String::new();
        while tenant != "Aria-Enfant" && Instant::now() < limite {
            thread::sleep(Duration::from_millis(20));
            tenant = fs::read_to_string(verrou_de(&commun)).unwrap_or_default();
        }
        let pendant = commun.verrouiller("Aria-MD").map(drop);
        enfant.kill().unwrap();
        enfant.wait().unwrap();
        assert!(pendant.unwrap_err().contains("Aria-Enfant"));
        assert_eq!(commun.verrouiller("Aria-MD").map(drop), Ok(()));
    }

    /// Une appli qui range un modèle sous le verrou le déclare avant de le rendre : elle ne s'attend pas elle-même.
    #[test]
    fn le_fil_qui_tient_deja_le_verrou_le_reprend() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let dehors = commun.verrouiller("Aria-Studio").unwrap();
        let dedans = commun.verrouiller("Aria-Studio").unwrap();
        // Les autres attendent les deux : un autre fil de la même appli, et une autre appli.
        let ailleurs = commun.clone();
        let autre_fil = thread::spawn(move || ailleurs.verrouiller("Aria-Studio").map(drop));
        assert!(autre_fil.join().unwrap().is_err());
        drop(dehors);
        assert!(commun.verrouiller("Aria-MD").is_err());
        drop(dedans);
        commun.verrouiller("Aria-MD").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn un_lecteur_qui_traine_ne_fait_que_retarder_le_suivant() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let verrou = commun.verrouiller("Aria-Studio").unwrap();
        let lecteur = fs::File::open(verrou_de(&commun)).unwrap();
        drop(verrou);
        // Windows garde le nom tant que le lecteur est là et refuse l'accès : ce n'est pas un dossier sans droits.
        let refus = commun.verrouiller("Aria-MD").map(drop).unwrap_err();
        assert!(refus.contains("en cours d'écriture"), "{refus}");
        drop(lecteur);
        commun.verrouiller("Aria-MD").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn un_dossier_sans_droit_d_ecriture_se_dit() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(NOM);
        fs::create_dir(&racine).unwrap();
        let droits = |arguments: &[&str]| {
            let sortie = std::process::Command::new("icacls")
                .arg(&racine)
                .args(arguments)
                .output()
                .unwrap();
            assert!(sortie.status.success(), "{sortie:?}");
        };
        // Tout le monde : ni fichier, ni dossier nouveau.
        droits(&["/deny", "*S-1-1-0:(WD,AD)"]);
        let refus = Commun::a(&racine)
            .attendre_au_plus(COURTE)
            .verrouiller("Aria-MD")
            .map(drop);
        // Rend la main au nettoyage du dossier temporaire.
        droits(&["/reset"]);
        let refus = refus.unwrap_err();
        assert!(refus.contains("ne s'écrit pas"), "{refus}");
    }

    #[test]
    fn le_dossier_ne_se_deplace_qu_une_fois() {
        let temp = tempfile::tempdir().unwrap();
        let origine = temp.path().join(NOM);
        fs::create_dir_all(origine.join("modeles")).unwrap();
        fs::write(origine.join("modeles").join("m.gguf"), "poids").unwrap();
        let vers = temp.path().join("D").join("Aria");
        let deplace = Commun::deplacer(&origine, &vers).unwrap();
        assert_eq!(deplace.racine(), vers);
        assert_eq!(Commun::depuis(&origine), deplace);
        assert_eq!(
            fs::read_to_string(vers.join("modeles").join("m.gguf")).unwrap(),
            "poids"
        );
        // L'ancien contenu reste : le supprimer est un geste de l'utilisateur.
        assert!(origine.join("modeles").join("m.gguf").is_file());
        assert!(Commun::deplacer(&origine, &temp.path().join("E")).is_err());
    }

    #[test]
    fn un_emplacement_relatif_ou_plein_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let origine = temp.path().join(NOM);
        assert!(Commun::deplacer(&origine, Path::new("relatif")).is_err());
        let plein = temp.path().join("plein");
        fs::create_dir_all(&plein).unwrap();
        fs::write(plein.join("x"), "x").unwrap();
        assert!(Commun::deplacer(&origine, &plein).is_err());
        assert!(!origine.join(AILLEURS).exists());
    }
}

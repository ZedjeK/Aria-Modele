//! Le dossier de données, `%USERPROFILE%\.Aria-<Nom>`, et ce qu'il contient. Tout ce que l'appli écrit va là :
//! rien dans `%APPDATA%`, `%LOCALAPPDATA%` ni `%TEMP%`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::{Erreur, identite};

#[cfg(windows)]
pub(crate) mod document;

#[cfg(windows)]
pub(crate) use document::ecrire_document;

/// Hors de Windows, un document s'écrit comme le reste.
#[cfg(not(windows))]
pub(crate) use self::ecrire_entier as ecrire_document;

/// Réécrit un fichier à sa place. Chez l'utilisateur, [`ecrire_document`] lui garde ce qu'il a en propre. Dans le dossier de
/// données, aucun fichier n'a rien de tel, et son nom ne reste à aucun moment sans fichier ([`ecrire_entier`]) : une lecture
/// à cet instant, ou le lancement qui suit une coupure de courant, y verrait des réglages d'usine.
pub(crate) fn reecrire_a_sa_place(dossier: &Dossier, chemin: &Path, contenu: &[u8]) -> Result<(), Erreur> {
    // Les vrais chemins : le registre des sauvegardes garde celui-ci sous une autre forme.
    let dedans = match (fs::canonicalize(chemin), fs::canonicalize(dossier.racine())) {
        (Ok(fichier), Ok(racine)) => fichier.starts_with(racine),
        _ => false,
    };
    if dedans {
        ecrire_entier(chemin, contenu)
    } else {
        ecrire_document(chemin, contenu)
    }
}

/// Un seul document de l'utilisateur se copie et se réécrit à la fois : à prendre avant la copie, à garder jusqu'à la
/// fin de l'écriture. Le remplacement laisse le nom sans fichier un court instant ; un autre fil y verrait un document
/// nouveau, et l'écrirait sans copie ni droits.
pub(crate) fn un_document_a_la_fois() -> MutexGuard<'static, ()> {
    static TOUR: Mutex<()> = Mutex::new(());
    TOUR.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Les réglages.
pub const FICHIER_REGLAGES: &str = "reglages.json";
/// Les 500 dernières opérations.
pub const FICHIER_JOURNAL: &str = "journal.json";
/// Une copie datée de chaque fichier avant qu'il soit modifié.
pub const DOSSIER_SAUVEGARDES: &str = "sauvegardes";
/// Le cache de l'interface, dont celui de WebView2.
pub const DOSSIER_CACHE: &str = "cache";
/// Les secrets, chiffrés par DPAPI pour le compte de l'utilisateur.
pub const DOSSIER_SECRETS: &str = "secrets";
/// L'exe installé et ce qu'il livre, pour une appli qui s'installe.
pub const DOSSIER_PROGRAMME: &str = "programme";
/// Les derniers fichiers ouverts, pour une appli qui les garde (module `fichiers`).
pub const FICHIER_RECENTS: &str = "recents.json";
/// Les réglages de Windows que l'appli a changés, tels qu'ils étaient (module `reglages-windows`).
pub const FICHIER_ORIGINES: &str = "windows-origine.json";

/// Le dossier de données d'une appli, et les chemins de ce qu'il contient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dossier {
    racine: PathBuf,
    /// Pour une appli élevée en permanence (décision 0017) : son dossier de `Program Files`, que seuls les
    /// administrateurs modifient. Le programme, les versions gardées et le travail des mises à jour y vont.
    reserve: Option<PathBuf>,
}

impl Dossier {
    /// Le dossier de données dans le profil de l'utilisateur : `USERPROFILE` sous Windows, `HOME` ailleurs.
    ///
    /// # Errors
    /// [`Erreur::ProfilIntrouvable`] si aucune des deux variables n'est définie.
    pub fn du_profil() -> Result<Self, Erreur> {
        let profil = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .filter(|p| !p.is_empty())
            .ok_or(Erreur::ProfilIntrouvable)?;
        Ok(Self::a(PathBuf::from(profil).join(identite::dossier_donnees())))
    }

    /// Un dossier de données à un endroit donné (tests, outils).
    pub fn a(racine: impl Into<PathBuf>) -> Self {
        Self {
            racine: racine.into(),
            reserve: None,
        }
    }

    /// Le même dossier, pour une appli élevée en permanence : tout ce qui se lance ou se remet en place va dans
    /// `programme`, hors du profil.
    #[must_use]
    pub fn avec_programme_reserve(mut self, programme: impl Into<PathBuf>) -> Self {
        self.reserve = Some(programme.into());
        self
    }

    /// Le dossier réservé d'une appli élevée en permanence ; rien pour une autre.
    pub fn reserve(&self) -> Option<&Path> {
        self.reserve.as_deref()
    }

    /// Crée le dossier et ses sous-dossiers s'ils manquent.
    ///
    /// # Errors
    /// [`Erreur::Fichier`] si un dossier ne peut pas être créé.
    pub fn preparer(&self) -> Result<(), Erreur> {
        for dossier in [
            self.racine.clone(),
            self.sauvegardes(),
            self.cache(),
            self.secrets(),
        ] {
            fs::create_dir_all(&dossier).map_err(|e| Erreur::fichier("création de", dossier, e))?;
        }
        Ok(())
    }

    /// La racine du dossier de données.
    pub fn racine(&self) -> &Path {
        &self.racine
    }

    /// `reglages.json`.
    pub fn reglages(&self) -> PathBuf {
        self.racine.join(FICHIER_REGLAGES)
    }

    /// `journal.json`.
    pub fn journal(&self) -> PathBuf {
        self.racine.join(FICHIER_JOURNAL)
    }

    /// `sauvegardes\`.
    pub fn sauvegardes(&self) -> PathBuf {
        self.racine.join(DOSSIER_SAUVEGARDES)
    }

    /// `cache\`.
    pub fn cache(&self) -> PathBuf {
        self.racine.join(DOSSIER_CACHE)
    }

    /// `cache\webview\` : le dossier de WebView2, qui sinon irait dans `%LOCALAPPDATA%`. Aussi pour une appli élevée
    /// (décision 0018) : son interface tourne sans droits, et WebView2 doit pouvoir y écrire.
    pub fn cache_webview(&self) -> PathBuf {
        self.cache().join("webview")
    }

    /// `secrets\`.
    pub fn secrets(&self) -> PathBuf {
        self.racine.join(DOSSIER_SECRETS)
    }

    /// `programme\`, ou le dossier réservé d'une appli élevée.
    pub fn programme(&self) -> PathBuf {
        self.reserve
            .clone()
            .unwrap_or_else(|| self.racine.join(DOSSIER_PROGRAMME))
    }

    /// Les versions gardées : `sauvegardes\versions\`, ou `versions\` à côté du programme d'une appli élevée.
    pub fn versions(&self) -> PathBuf {
        match &self.reserve {
            Some(reserve) => reserve.join(crate::installation::DOSSIER_VERSIONS),
            None => self.sauvegardes().join(crate::installation::DOSSIER_VERSIONS),
        }
    }

    /// Le dossier de travail de l'installation.
    pub fn travail_installation(&self) -> PathBuf {
        self.reserve
            .clone()
            .unwrap_or_else(|| self.cache())
            .join("installation")
    }

    /// Le dossier de travail d'une mise à jour : le zip y est téléchargé, vérifié et décompressé.
    pub fn travail_mise_a_jour(&self) -> PathBuf {
        self.reserve
            .clone()
            .unwrap_or_else(|| self.cache())
            .join("mise-a-jour")
    }
}

/// Un chemin tel que l'utilisateur le lit : sans le préfixe `\\?\` que Windows donne aux chemins complets
/// (`\\?\UNC\serveur\partage` redevient `\\serveur\partage`).
pub fn chemin_lisible(chemin: &Path) -> String {
    let texte = chemin.display().to_string();
    if let Some(reste) = texte.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{reste}");
    }
    match texte.strip_prefix(r"\\?\") {
        Some(reste) => reste.to_owned(),
        None => texte,
    }
}

/// Ce nom de fichier ou de dossier désigne-t-il un périphérique de Windows (`CON`, `NUL`, `COM1`…) ? Windows le lit
/// ainsi quelle que soit l'extension (`nul.txt`) et malgré les espaces et les points qui le terminent : un fichier de
/// ce nom ne se lit ni ne s'écrit, il s'adresse au périphérique.
pub fn nom_de_peripherique(nom: &str) -> bool {
    // Windows retire les espaces et les points de la fin, puis lit ce qui précède le premier point.
    let nom = nom.trim_end_matches([' ', '.']);
    let base = nom.split('.').next().unwrap_or_default().trim_end_matches(' ');
    let base = base.to_ascii_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    // COM0 à COM9 et LPT0 à LPT9, et leurs formes en exposant (COM¹, LPT²…).
    ["COM", "LPT"].iter().any(|prefixe| {
        base.strip_prefix(prefixe).is_some_and(|numero| {
            let mut caracteres = numero.chars();
            matches!(
                (caracteres.next(), caracteres.next()),
                (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        })
    })
}

/// Combien de noms sont essayés avant de renoncer : chacun n'est pris que par un reste d'une écriture coupée.
const ESSAIS_PROVISOIRE: usize = 1000;

/// Écrit un fichier en entier sans jamais le laisser à moitié écrit : dans un provisoire neuf du même dossier
/// d'abord, puis remplacement. Aucun fichier déjà là ne sert de provisoire : à côté d'un fichier de l'utilisateur,
/// un `.tmp` est peut-être à lui.
///
/// # Errors
/// [`Erreur::Fichier`] si l'écriture ou le remplacement échoue ; le fichier d'origine reste alors intact.
pub fn ecrire_entier(chemin: &Path, contenu: &[u8]) -> Result<(), Erreur> {
    let parent = chemin.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(parent).map_err(|e| Erreur::fichier("création de", parent, e))?;
    let provisoire = creer_neuf(noms_provisoires(parent), &mut fs::File::options())
        .map_err(|e| Erreur::fichier("écriture de", chemin, e))?;
    // Sous Windows, rename remplace la cible existante (MoveFileEx avec MOVEFILE_REPLACE_EXISTING).
    remplir_et_placer(chemin, contenu, provisoire, |provisoire| {
        fs::rename(provisoire, chemin)
    })
}

/// Écrit le contenu dans le provisoire, puis `placer` le met à la place de `chemin` ; un échec le retire.
fn remplir_et_placer(
    chemin: &Path,
    contenu: &[u8],
    (provisoire, mut fichier): (PathBuf, fs::File),
    placer: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), Erreur> {
    let ecrit = fichier.write_all(contenu).and_then(|()| fichier.sync_all());
    drop(fichier);
    let resultat = ecrit
        .map_err(|e| Erreur::fichier("écriture de", chemin, e))
        .and_then(|()| placer(&provisoire).map_err(|e| Erreur::fichier("remplacement de", chemin, e)));
    if resultat.is_err() {
        // Le provisoire a été créé ici : il est à nous.
        let _ = fs::remove_file(&provisoire);
    }
    resultat
}

/// Les noms essayés pour un provisoire : propres à ce processus, jamais deux fois le même, et courts, pour qu'un
/// fichier au nom déjà long s'écrive aussi.
fn noms_provisoires(dossier: &Path) -> impl Iterator<Item = PathBuf> {
    static SUIVANT: AtomicU64 = AtomicU64::new(0);
    std::iter::repeat_with(move || {
        let numero = SUIVANT.fetch_add(1, Ordering::Relaxed);
        dossier.join(format!(".aria-{}-{numero}.tmp", std::process::id()))
    })
    .take(ESSAIS_PROVISOIRE)
}

/// Est-ce le nom d'un provisoire, laissé là par une écriture coupée ?
pub(crate) fn est_provisoire(nom: &str) -> bool {
    nom.starts_with(".aria-") && nom.ends_with(".tmp")
}

/// Crée le premier fichier dont le nom est libre : `create_new` ne reprend ni un fichier, ni un lien déjà là.
fn creer_neuf(
    noms: impl IntoIterator<Item = PathBuf>,
    options: &mut fs::OpenOptions,
) -> io::Result<(PathBuf, fs::File)> {
    for nom in noms {
        match options.write(true).create_new(true).open(&nom) {
            Ok(fichier) => return Ok((nom, fichier)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "aucun nom libre pour le fichier provisoire",
    ))
}

/// Les pauses, en millisecondes, avant de relire un registre qu'un autre programme tient (antivirus, synchronisation,
/// sauvegarde) : il le rend d'ordinaire presque aussitôt. 155 ms en tout, pas plus de 200 : l'appelant est parfois le
/// fil de la fenêtre.
const PAUSES_REGISTRE: [u64; 5] = [5, 10, 20, 40, 80];

/// Lit un registre du socle (journal, origines des sauvegardes, récents, dossier commun), que l'appelant change puis
/// réécrit en entier.
/// Seul un fichier absent vaut un registre vide. Abîmé, le registre repart de zéro ; avec `illisible`, il est d'abord
/// mis de côté sous ce nom, une seule fois : le premier gardé n'est jamais remplacé.
///
/// # Errors
/// Le fichier est là mais ne se lit pas, ou ne peut pas être mis de côté. L'appelant n'écrit alors rien : perdre une
/// ligne vaut mieux que perdre le registre.
pub(crate) fn lire_registre<T: DeserializeOwned + Default>(
    chemin: &Path,
    illisible: Option<&str>,
) -> io::Result<T> {
    let Some(octets) = lire_avec_patience(chemin, std::thread::sleep)? else {
        return Ok(T::default());
    };
    if let Ok(registre) = serde_json::from_slice(&octets) {
        return Ok(registre);
    }
    if let Some(nom) = illisible {
        let cote = chemin.with_file_name(nom);
        if !cote.exists() {
            fs::rename(chemin, cote)?;
        }
    }
    Ok(T::default())
}

/// Le contenu d'un fichier, `None` s'il n'existe pas. Toute autre erreur fait attendre puis relire, le temps de
/// [`PAUSES_REGISTRE`].
pub(crate) fn lire_avec_patience(
    chemin: &Path,
    mut dormir: impl FnMut(Duration),
) -> io::Result<Option<Vec<u8>>> {
    let mut pauses = PAUSES_REGISTRE.iter();
    loop {
        match fs::read(chemin) {
            Ok(octets) => return Ok(Some(octets)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => match pauses.next() {
                Some(pause) => dormir(Duration::from_millis(*pause)),
                None => return Err(e),
            },
        }
    }
}

/// Pour les tests : tient un fichier comme un antivirus ou une synchronisation. Windows refuse de le lire, mais le
/// laisse remplacer ; c'est ainsi qu'un registre lu « vide » se faisait écraser.
#[cfg(all(test, windows))]
pub(crate) fn tenir(fichier: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_DELETE: u32 = 4;
    fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_DELETE)
        .open(fichier)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;

    #[test]
    fn un_chemin_se_lit_sans_le_prefixe_de_windows() {
        let lisible = |chemin: &str| chemin_lisible(Path::new(chemin));
        assert_eq!(lisible(r"\\?\C:\Users\notes.md"), r"C:\Users\notes.md");
        assert_eq!(
            lisible(r"\\?\UNC\serveur\partage\a.txt"),
            r"\\serveur\partage\a.txt"
        );
        assert_eq!(lisible(r"C:\Users\notes.md"), r"C:\Users\notes.md");
        assert_eq!(lisible(r"\\serveur\partage"), r"\\serveur\partage");
        // Une erreur montrée à l'utilisateur aussi.
        let ecriture = Erreur::fichier("écriture de", r"\\?\C:\notes.md", io::Error::other("refusée"));
        assert_eq!(ecriture.to_string(), r"écriture de C:\notes.md : refusée");
        let absent = Erreur::AbsentASauvegarder(PathBuf::from(r"\\?\C:\notes.md"));
        assert!(absent.to_string().ends_with(r" : C:\notes.md"), "{absent}");
    }

    #[test]
    fn une_appli_elevee_ne_garde_rien_a_lancer_dans_le_profil() {
        let profil = Dossier::a("profil");
        let reserve = Path::new("programmes");
        let eleve = profil.clone().avec_programme_reserve(reserve);
        assert_eq!(profil.reserve(), None);
        assert_eq!(eleve.reserve(), Some(reserve));
        for chemin in [
            eleve.programme(),
            eleve.versions(),
            eleve.travail_installation(),
            eleve.travail_mise_a_jour(),
        ] {
            assert!(chemin.starts_with(reserve), "{}", chemin.display());
        }
        // Les données restent dans le profil.
        assert_eq!(eleve.reglages(), profil.reglages());
        assert_eq!(eleve.sauvegardes(), profil.sauvegardes());
        // Le cache d'affichage aussi : l'interface tourne sans droits (décision 0018).
        assert_eq!(eleve.cache_webview(), profil.cache_webview());
        for chemin in [profil.programme(), profil.versions(), profil.cache_webview()] {
            assert!(chemin.starts_with("profil"), "{}", chemin.display());
        }
    }

    #[test]
    fn preparer_cree_les_sous_dossiers() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        for d in [
            dossier.racine().to_path_buf(),
            dossier.sauvegardes(),
            dossier.cache(),
            dossier.secrets(),
        ] {
            assert!(d.is_dir(), "{} manque", d.display());
        }
        // Le dossier programme\ n'existe que pour une appli installée.
        assert!(!dossier.programme().exists());
    }

    #[test]
    fn preparer_deux_fois_ne_casse_rien() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        dossier.preparer().unwrap();
    }

    #[test]
    fn le_cache_de_webview2_est_dans_le_dossier_de_donnees() {
        let dossier = Dossier::a("/x/.Aria-Essai");
        assert!(dossier.cache_webview().starts_with(dossier.racine()));
    }

    #[test]
    fn ecrire_entier_remplace_sans_laisser_de_fichier_provisoire() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join("a.json");
        ecrire_entier(&chemin, b"un").unwrap();
        ecrire_entier(&chemin, b"deux").unwrap();
        assert_eq!(fs::read_to_string(&chemin).unwrap(), "deux");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn un_fichier_de_l_appli_ne_manque_a_aucun_moment_pendant_sa_reecriture() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::write(dossier.reglages(), "avant").unwrap();
        // La forme que garde le registre des sauvegardes.
        let reglages = fs::canonicalize(dossier.reglages()).unwrap();
        let fini = AtomicBool::new(false);
        let (ecrits, absences) = std::thread::scope(|fils| {
            let lecteur = fils.spawn(|| {
                let mut absences = 0;
                while !fini.load(Ordering::Relaxed) {
                    absences += u32::from(matches!(reglages.try_exists(), Ok(false)));
                }
                absences
            });
            let ecrits =
                (0..200).try_for_each(|_| reecrire_a_sa_place(&dossier, &reglages, "après".as_bytes()));
            fini.store(true, Ordering::Relaxed);
            (ecrits, lecteur.join().unwrap())
        });
        ecrits.unwrap();
        assert_eq!(absences, 0, "des lectures sans fichier");
        assert_eq!(fs::read_to_string(&reglages).unwrap(), "après");
    }

    #[test]
    fn les_noms_de_peripherique_de_windows_se_reconnaissent() {
        for nom in [
            "con",
            "CON",
            "Prn",
            "aux",
            "nul",
            "NUL.txt",
            "nul.tar.gz",
            "nul ",
            "nul.",
            "con .txt",
            "COM1",
            "com9",
            "COM0",
            "lpt1.dat",
            "LPT9",
            "COM\u{b9}",
            "lpt\u{b2}.md",
            "CONIN$",
            "conout$",
        ] {
            assert!(nom_de_peripherique(nom), "{nom:?}");
        }
        for nom in [
            "",
            "console",
            "nulle.txt",
            "com10",
            "com",
            "lpt",
            "communiqué.md",
            "aux1",
            "a.nul",
            "document.md",
            "con-1",
            "annuaire",
            "COMPTE.txt",
        ] {
            assert!(!nom_de_peripherique(nom), "{nom:?}");
        }
    }

    #[test]
    fn ecrire_entier_ne_touche_pas_un_tmp_de_l_utilisateur() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join("notes.md");
        let voisin = temp.path().join("notes.md.tmp");
        fs::write(&chemin, "avant").unwrap();
        fs::write(&voisin, "à moi").unwrap();
        ecrire_entier(&chemin, b"apres").unwrap();
        assert_eq!(fs::read_to_string(&chemin).unwrap(), "apres");
        assert_eq!(fs::read_to_string(&voisin).unwrap(), "à moi");
    }

    #[test]
    fn un_provisoire_saute_un_nom_deja_pris_sans_le_toucher() {
        let temp = tempfile::tempdir().unwrap();
        let pris = temp.path().join("pris");
        let libre = temp.path().join("libre");
        fs::write(&pris, "à moi").unwrap();
        let options = &mut fs::File::options();
        let (choisi, _fichier) = creer_neuf([pris.clone(), libre.clone()], options).unwrap();
        assert_eq!(choisi, libre);
        assert_eq!(fs::read_to_string(&pris).unwrap(), "à moi");
        assert!(creer_neuf([pris], options).is_err());
    }

    #[test]
    fn un_provisoire_se_reconnait_a_son_nom() {
        let provisoire = noms_provisoires(Path::new("")).next().unwrap();
        assert!(est_provisoire(&provisoire.to_string_lossy()));
        for nom in ["notes.tmp", ".aria-notes.md", "2026-11-21_19-05-00_.aria-1-0.tmp"] {
            assert!(!est_provisoire(nom), "{nom}");
        }
    }

    #[test]
    fn un_registre_absent_vaut_vide_sans_attendre() {
        let temp = tempfile::tempdir().unwrap();
        let lu = lire_avec_patience(&temp.path().join("absent.json"), |_| panic!("rien à attendre"));
        assert_eq!(lu.unwrap(), None);
    }

    #[cfg(windows)]
    #[test]
    fn un_registre_tenu_un_instant_se_lit_des_qu_il_est_rendu() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join("registre.json");
        fs::write(&chemin, "[1]").unwrap();
        let mut tenu = Some(tenir(&chemin).unwrap());
        let mut pauses = 0;
        let lu = lire_avec_patience(&chemin, |_| {
            pauses += 1;
            if pauses == 2 {
                tenu = None;
            }
        });
        assert_eq!(lu.unwrap(), Some(b"[1]".to_vec()));
        assert!(tenu.is_none() && pauses == 2, "{pauses} pauses");
    }

    #[cfg(windows)]
    #[test]
    fn un_registre_tenu_trop_longtemps_rend_une_erreur_apres_200_ms_au_plus() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join("registre.json");
        fs::write(&chemin, "[1]").unwrap();
        let _tenu = tenir(&chemin).unwrap();
        let mut attente = Duration::ZERO;
        assert!(lire_avec_patience(&chemin, |pause| attente += pause).is_err());
        assert!(attente <= Duration::from_millis(200), "{attente:?}");
    }

    #[test]
    fn ecrire_entier_qui_echoue_ne_laisse_rien_derriere_lui() {
        let temp = tempfile::tempdir().unwrap();
        // La cible est un dossier non vide : le remplacement ne peut pas se faire.
        let cible = temp.path().join("cible");
        fs::create_dir(&cible).unwrap();
        fs::write(cible.join("dedans"), "x").unwrap();
        assert!(ecrire_entier(&cible, b"un").is_err());
        let restes: Vec<_> = fs::read_dir(temp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(restes, ["cible"]);
    }
}

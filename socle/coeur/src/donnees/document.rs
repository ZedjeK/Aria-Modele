//! L'écriture d'un document de l'utilisateur, sous Windows. Un renommage mettrait à sa place un fichier neuf, avec ce
//! que donne son dossier ; `ReplaceFileW` laisse au document déjà là ce qui lui est propre : ses droits, ses flux
//! attachés, sa date de création, ses attributs. Les fichiers du socle n'ont rien de tel et gardent
//! [`ecrire_entier`].
//!
//! Là où Windows ne fait pas ce remplacement (FAT, certains partages et dossiers synchronisés, un dossier qui ne laisse
//! pas changer les droits), reste le renommage : le document garde ses droits, ou l'écriture s'arrête et le dit ; ses
//! flux, sa date de création et ses attributs repartent de zéro.
//!
//! `ReplaceFileW` fait deux renommages : entre les deux, un court instant, le document n'est plus sous son nom. Si
//! Windows refuse le second, l'ancien document, sous un nom choisi ici, reprend sa place. Si le courant se coupe là, il
//! manque, et la copie faite avant se restaure depuis le Journal : un fichier du dossier de données ne passe donc pas par
//! ici ([`super::reecrire_a_sa_place`]). Dans l'appli, l'appelant tient [`super::un_document_a_la_fois`].

use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, thread};

use windows::Win32::Foundation::{
    ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_SHARING_VIOLATION,
    ERROR_UNABLE_TO_MOVE_REPLACEMENT, ERROR_UNABLE_TO_MOVE_REPLACEMENT_2, ERROR_UNABLE_TO_REMOVE_REPLACED,
    WIN32_ERROR,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetFileSecurityW, PSECURITY_DESCRIPTOR, SE_DACL_AUTO_INHERIT_REQ,
    SE_DACL_PROTECTED, SECURITY_DESCRIPTOR_CONTROL, SetFileSecurityW,
};
use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::HSTRING;

use super::{chemin_lisible, creer_neuf, ecrire_entier, noms_provisoires, remplir_et_placer};
use crate::Erreur;

/// Un antivirus ou l'indexeur tient parfois un fichier quelques instants : le geste se refait, pendant une
/// demi-seconde au plus.
const ESSAIS: u32 = 10;
const PAUSE: Duration = Duration::from_millis(50);

/// Un autre programme tient l'un des fichiers. Les deux ont gardé leur nom : le geste peut se refaire.
const TENU: [WIN32_ERROR; 3] = [
    ERROR_SHARING_VIOLATION,
    ERROR_UNABLE_TO_REMOVE_REPLACED,
    ERROR_UNABLE_TO_MOVE_REPLACEMENT,
];

/// Le système de fichiers ne connaît pas l'opération (FAT, certains partages) : elle n'existe pas chez lui, il la dit
/// non prise en charge, ou il en refuse les paramètres, qui sont pourtant toujours les mêmes.
const INCONNU: [WIN32_ERROR; 3] = [
    ERROR_INVALID_FUNCTION,
    ERROR_NOT_SUPPORTED,
    ERROR_INVALID_PARAMETER,
];

/// [`ecrire_entier`], pour un document de l'utilisateur : s'il existe déjà, il garde ses droits, ses flux attachés, sa
/// date de création et ses attributs. Un lien est suivi : c'est le document qui change, pas le lien.
///
/// # Errors
/// [`Erreur::Fichier`] si ses droits ne peuvent pas être gardés, si un autre programme le tient, ou si l'écriture
/// échoue ; l'original reste alors intact.
pub(crate) fn ecrire_document(chemin: &Path, contenu: &[u8]) -> Result<(), Erreur> {
    // Un document nouveau n'a encore rien en propre.
    if matches!(chemin.try_exists(), Ok(false)) {
        return ecrire_entier(chemin, contenu);
    }
    // Le vrai chemin, liens suivis ; sous cette forme, il peut aussi dépasser 260 caractères.
    let document = fs::canonicalize(chemin).unwrap_or_else(|_| chemin.to_path_buf());
    let dossier = document.parent().unwrap_or(Path::new(""));
    // Personne d'autre ne l'ouvre tant qu'il n'a pas les droits du document.
    let (provisoire, fichier) = creer_neuf(noms_provisoires(dossier), fs::File::options().share_mode(0))
        .map_err(|e| Erreur::fichier("écriture de", chemin, e))?;
    let droits = match donner_les_droits(&document, &provisoire) {
        Ok(droits) => droits,
        Err(e) => {
            drop(fichier);
            let _ = fs::remove_file(&provisoire);
            return Err(Erreur::fichier("garde des droits de", chemin, e));
        }
    };
    remplir_et_placer(chemin, contenu, (provisoire, fichier), |provisoire| {
        let ancien = nom_libre(dossier)?;
        let Some(droits) = droits else {
            return mettre_en_place(&document, provisoire, &ancien, || {
                remplacer(&document, provisoire, &ancien)
            });
        };
        let place = mettre_en_place(&document, provisoire, &ancien, || {
            droits.sans_suivre_le_dossier().poser(&document)?;
            remplacer(&document, provisoire, &ancien)
        });
        // Remplacé ou non, le document suit de nouveau son dossier comme avant. Si Windows le refusait, il aurait tout
        // de même les bons droits.
        let _ = droits.poser(&document);
        place
    })
}

/// Un nom libre pour l'ancien document, le temps du remplacement : `ReplaceFileW` écraserait un fichier déjà là.
fn nom_libre(dossier: &Path) -> io::Result<PathBuf> {
    noms_provisoires(dossier)
        .find(|nom| fs::symlink_metadata(nom).is_err())
        .ok_or_else(|| io::ErrorKind::AlreadyExists.into())
}

/// Donne au provisoire, encore vide, les droits du document : son contenu n'est à aucun moment plus ouvert que lui, et
/// un simple renommage les garde aussi. Renvoie ces droits, ou rien si le dossier a déjà donné les mêmes, le cas le
/// plus courant.
fn donner_les_droits(document: &Path, provisoire: &Path) -> io::Result<Option<Droits>> {
    let droits = match Droits::lire(document) {
        Err(e) if code(&e).is_some_and(|c| INCONNU.contains(&c)) => return Ok(None),
        lus => lus?,
    };
    if Droits::lire(provisoire)? == droits {
        return Ok(None);
    }
    droits.poser(provisoire)?;
    Ok(Some(droits))
}

/// Met le provisoire, écrit et fermé, à la place du document. `remplacer` est l'appel à Windows, reçu à part : un vrai
/// disque ne donne pas tous ses échecs sur demande.
fn mettre_en_place(
    document: &Path,
    provisoire: &Path,
    ancien: &Path,
    remplacer: impl FnMut() -> io::Result<()>,
) -> io::Result<()> {
    let Err(e) = insister(remplacer) else {
        let _ = insister(|| fs::remove_file(ancien));
        return Ok(());
    };
    // Arrêté entre les deux renommages : l'ancien reprend d'abord sa place. Si un autre programme l'a prise, son fichier
    // reste, et l'erreur dit où est l'ancien.
    if code(&e) == Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2)
        && (document.exists() || insister(|| fs::rename(ancien, document)).is_err())
    {
        let ou = chemin_lisible(ancien);
        return Err(io::Error::other(format!("{e} ; l'ancien contenu est dans {ou}")));
    }
    // Dernier recours, quelle que soit la raison : ce système de fichiers ne sait pas remplacer, un partage ou une
    // synchronisation l'empêche, le dossier ne laisse pas changer les droits (Windows le demande toujours), ou le
    // document vient de disparaître. Les deux fichiers ont leur nom, et le provisoire les droits du document : le
    // renommer les garde. Un document en lecture seule ou tenu refuse aussi le renommage : la première erreur le dit.
    fs::rename(provisoire, document).map_err(|_| e)
}

/// Refait le geste tant qu'un autre programme tient le fichier, [`ESSAIS`] fois au plus.
fn insister(mut geste: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..ESSAIS {
        match geste() {
            Err(e) if code(&e).is_some_and(|c| TENU.contains(&c)) => thread::sleep(PAUSE),
            fini => return fini,
        }
    }
    geste()
}

fn code(erreur: &io::Error) -> Option<WIN32_ERROR> {
    let code = erreur.raw_os_error()?;
    u32::try_from(code).ok().map(WIN32_ERROR)
}

/// `ReplaceFileW` : `document` prend le contenu de `provisoire` et garde ce qui lui est propre ; l'ancien va sous le nom
/// `ancien`. Aucun drapeau : une information qui ne peut pas être gardée est une erreur, jamais une perte tue.
#[allow(unsafe_code)]
fn remplacer(document: &Path, provisoire: &Path, ancien: &Path) -> io::Result<()> {
    let [document, provisoire, ancien] = [document, provisoire, ancien].map(|c| HSTRING::from(c.as_os_str()));
    // SAFETY : les trois chemins vivent pendant l'appel ; les deux derniers paramètres sont réservés, et vides.
    unsafe { ReplaceFileW(&document, &provisoire, &ancien, REPLACE_FILE_FLAGS(0), None, None) }.map_err(|e| {
        match WIN32_ERROR::from_error(&e).and_then(|c| i32::try_from(c.0).ok()) {
            Some(code) => io::Error::from_raw_os_error(code),
            None => io::Error::other(e),
        }
    })
}

/// Les droits d'un fichier, tels que Windows les range : d'un bloc, en mots de quatre octets.
#[derive(Debug, PartialEq, Eq)]
struct Droits(Vec<u32>);

impl Droits {
    #[allow(unsafe_code)]
    fn lire(chemin: &Path) -> io::Result<Self> {
        let chemin = HSTRING::from(chemin.as_os_str());
        let quoi = DACL_SECURITY_INFORMATION.0;
        let mut taille = 0;
        // SAFETY : sans tampon, l'appel n'écrit que la taille qu'il faut, dans une variable locale.
        let _ = unsafe { GetFileSecurityW(&chemin, quoi, None, 0, &raw mut taille) };
        if taille == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut mots = vec![0_u32; taille.div_ceil(4) as usize];
        let bloc = PSECURITY_DESCRIPTOR(mots.as_mut_ptr().cast());
        // SAFETY : `bloc` fait au moins `taille` octets et vit pendant l'appel, comme le chemin.
        if unsafe { GetFileSecurityW(&chemin, quoi, Some(bloc), taille, &raw mut taille) }.as_bool() {
            Ok(Self(mots))
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Pose ces droits, et eux seuls : rien n'est ajouté de ce que donne le dossier.
    #[allow(unsafe_code)]
    fn poser(&self, chemin: &Path) -> io::Result<()> {
        // Sans cette demande, Windows oublierait que le fichier suit son dossier.
        let demande = self.avec(SE_DACL_AUTO_INHERIT_REQ);
        let chemin = HSTRING::from(chemin.as_os_str());
        let bloc = PSECURITY_DESCRIPTOR(demande.0.as_ptr().cast_mut().cast());
        // SAFETY : `bloc` a été rempli par Windows et n'est que lu ; il vit pendant l'appel, comme le chemin.
        if unsafe { SetFileSecurityW(&chemin, DACL_SECURITY_INFORMATION, bloc) }.as_bool() {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Les mêmes droits, que le dossier ne complète plus. `ReplaceFileW` recalcule ce qu'un document tient de son
    /// dossier : venu d'un dossier plus fermé, il serait plus ouvert après l'écriture qu'avant.
    fn sans_suivre_le_dossier(&self) -> Self {
        self.avec(SE_DACL_PROTECTED)
    }

    /// Le bloc commence par deux octets de version, puis deux de réglages.
    fn avec(&self, reglage: SECURITY_DESCRIPTOR_CONTROL) -> Self {
        let mut mots = self.0.clone();
        if let Some(tete) = mots.first_mut() {
            *tete |= u32::from(reglage.0) << 16;
        }
        Self(mots)
    }
}

/// Ce qu'un document a en propre, posé et relu par les outils de Windows, pas par le code essayé.
#[cfg(test)]
pub(crate) mod essais {
    use std::fs::{self, FileTimes};
    use std::os::windows::fs::{FileTimesExt, MetadataExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, SystemTime};

    /// L'attribut « caché » (`FILE_ATTRIBUTE_HIDDEN`).
    const CACHE: u32 = 2;

    #[derive(Debug, PartialEq, Eq)]
    pub struct Propre {
        droits: String,
        flux: String,
        creation: SystemTime,
        cache: bool,
    }

    pub fn icacls(chemin: &Path, reglages: &[&str]) -> String {
        let sortie = Command::new("icacls")
            .arg(chemin)
            .args(reglages)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
        String::from_utf8_lossy(&sortie.stdout).into_owned()
    }

    fn flux(chemin: &Path) -> PathBuf {
        let mut nom = chemin.as_os_str().to_owned();
        nom.push(":essai");
        nom.into()
    }

    pub fn relever(chemin: &Path) -> Propre {
        let infos = fs::metadata(chemin).unwrap();
        Propre {
            droits: icacls(chemin, &[]),
            flux: fs::read_to_string(flux(chemin)).unwrap_or_else(|e| e.to_string()),
            creation: infos.created().unwrap(),
            cache: infos.file_attributes() & CACHE != 0,
        }
    }

    /// Un document qui ne ressemble pas à ce que donne son dossier : des droits à son seul propriétaire, un flux attaché,
    /// une date de création ancienne, caché.
    pub fn creer(chemin: &Path, contenu: &str) -> Propre {
        let mut options = fs::File::options();
        options.write(true).create_new(true).attributes(CACHE);
        let mut fichier = options.open(chemin).unwrap();
        std::io::Write::write_all(&mut fichier, contenu.as_bytes()).unwrap();
        fs::write(flux(chemin), "à garder").unwrap();
        let creation = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        fichier.set_times(FileTimes::new().set_created(creation)).unwrap();
        drop(fichier);
        // `OWNER RIGHTS` : le propriétaire, quel que soit le compte qui joue le test.
        icacls(chemin, &["/inheritance:r", "/grant:r", "*S-1-3-4:F"]);
        let propre = relever(chemin);
        assert!(
            propre.cache && propre.creation == creation && propre.flux == "à garder",
            "{propre:?}"
        );
        propre
    }
}

#[cfg(test)]
mod tests {
    use super::essais::{creer, icacls, relever};
    use super::*;

    /// Les noms du dossier, triés : un reste s'y verrait.
    fn noms(dossier: &Path) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(dossier)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        noms
    }

    fn echec(code: WIN32_ERROR) -> io::Error {
        io::Error::from_raw_os_error(i32::try_from(code.0).unwrap())
    }

    /// Un document, son provisoire déjà écrit, et le nom de l'ancien.
    fn en_place(dossier: &Path) -> [PathBuf; 3] {
        let chemins = ["notes.md", "provisoire", "ancien"].map(|nom| dossier.join(nom));
        fs::write(&chemins[0], "avant").unwrap();
        fs::write(&chemins[1], "après").unwrap();
        chemins
    }

    #[test]
    fn un_nom_accentue_et_un_chemin_de_plus_de_260_caracteres() {
        let temp = tempfile::tempdir().unwrap();
        // Le préfixe laisse aussi `icacls` lire ce chemin.
        let racine = fs::canonicalize(temp.path()).unwrap();
        let dossier = racine.join("é".repeat(120)).join("à".repeat(120));
        fs::create_dir_all(&dossier).unwrap();
        let document = dossier.join("communiqué « été ».md");
        assert!(document.as_os_str().len() > 260);
        let propre = creer(&document, "avant");
        // Le chemin tel que l'appli le reçoit, sans préfixe.
        let recu = PathBuf::from(chemin_lisible(&document));
        ecrire_document(&recu, "après".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(relever(&document), propre);
        assert_eq!(noms(&dossier), ["communiqué « été ».md"]);
    }

    #[test]
    fn un_document_nouveau_s_ecrit_et_prend_ce_que_donne_son_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let document = temp.path().join("nouveau").join("notes.md");
        ecrire_document(&document, b"un").unwrap();
        assert_eq!(fs::read(&document).unwrap(), b"un");
        assert_eq!(noms(document.parent().unwrap()), ["notes.md"]);
    }

    #[test]
    fn un_document_en_lecture_seule_refuse_et_reste_intact() {
        let temp = tempfile::tempdir().unwrap();
        let document = temp.path().join("notes.md");
        fs::write(&document, "avant").unwrap();
        let mut droits = fs::metadata(&document).unwrap().permissions();
        droits.set_readonly(true);
        fs::set_permissions(&document, droits.clone()).unwrap();
        let erreur = ecrire_document(&document, b"apres").unwrap_err().to_string();
        assert!(erreur.starts_with("remplacement de"), "{erreur}");
        assert_eq!(fs::read_to_string(&document).unwrap(), "avant");
        assert!(fs::metadata(&document).unwrap().permissions().readonly());
        assert_eq!(noms(temp.path()), ["notes.md"]);
        #[allow(clippy::permissions_set_readonly_false)]
        droits.set_readonly(false);
        fs::set_permissions(&document, droits).unwrap();
    }

    #[test]
    fn un_document_tenu_par_un_autre_programme_refuse_et_reste_intact() {
        let temp = tempfile::tempdir().unwrap();
        let document = temp.path().join("notes.md");
        fs::write(&document, "avant").unwrap();
        // Lecture et écriture partagées, pas la suppression : le cas courant d'un éditeur.
        let tenu = fs::File::options()
            .read(true)
            .share_mode(3)
            .open(&document)
            .unwrap();
        assert!(ecrire_document(&document, b"apres").is_err());
        drop(tenu);
        assert_eq!(fs::read_to_string(&document).unwrap(), "avant");
        assert_eq!(noms(temp.path()), ["notes.md"]);
    }

    #[test]
    fn un_document_tenu_un_instant_finit_par_s_ecrire() {
        let temp = tempfile::tempdir().unwrap();
        let [document, provisoire, ancien] = en_place(temp.path());
        let mut tenu = Some(
            fs::File::options()
                .read(true)
                .share_mode(3)
                .open(&document)
                .unwrap(),
        );
        let mut essais = 0;
        mettre_en_place(&document, &provisoire, &ancien, || {
            essais += 1;
            if essais == 3 {
                tenu = None;
            }
            remplacer(&document, &provisoire, &ancien)
        })
        .unwrap();
        assert_eq!(essais, 3);
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(noms(temp.path()), ["notes.md"]);
    }

    #[test]
    fn un_document_atteint_par_une_jonction_change_a_sa_vraie_place() {
        let temp = tempfile::tempdir().unwrap();
        let vrai = temp.path().join("vrai");
        fs::create_dir(&vrai).unwrap();
        let propre = creer(&vrai.join("notes.md"), "avant");
        let jonction = temp.path().join("jonction");
        let pose = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .args([&jonction, &vrai])
            .output()
            .unwrap();
        assert!(pose.status.success(), "{pose:?}");
        ecrire_document(&jonction.join("notes.md"), "après".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(vrai.join("notes.md")).unwrap(), "après");
        assert_eq!(relever(&vrai.join("notes.md")), propre);
        assert_eq!(noms(&vrai), ["notes.md"]);
        assert!(fs::symlink_metadata(&jonction).unwrap().is_symlink());
    }

    /// Un document déplacé d'un dossier fermé vers un dossier plus ouvert : ses droits restent ceux du premier.
    fn venu_d_un_dossier_ferme(racine: &Path) -> PathBuf {
        let [ferme, ouvert] = ["ferme", "ouvert"].map(|nom| racine.join(nom));
        fs::create_dir(&ferme).unwrap();
        fs::create_dir(&ouvert).unwrap();
        icacls(&ferme, &["/inheritance:r", "/grant:r", "*S-1-3-4:(OI)(CI)F"]);
        icacls(&ouvert, &["/grant", "*S-1-5-11:(OI)(CI)M"]);
        let document = ouvert.join("notes.md");
        fs::write(ferme.join("notes.md"), "avant").unwrap();
        fs::rename(ferme.join("notes.md"), &document).unwrap();
        document
    }

    #[test]
    fn un_document_venu_d_un_dossier_plus_ferme_ne_prend_pas_les_droits_du_nouveau() {
        let temp = tempfile::tempdir().unwrap();
        let document = venu_d_un_dossier_ferme(temp.path());
        let droits = Droits::lire(&document).unwrap();
        ecrire_document(&document, "après".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(
            Droits::lire(&document).unwrap(),
            droits,
            "{}",
            icacls(&document, &[])
        );
        assert_eq!(noms(document.parent().unwrap()), ["notes.md"]);
    }

    #[test]
    fn une_ecriture_refusee_rend_au_document_ses_droits_a_l_identique() {
        let temp = tempfile::tempdir().unwrap();
        let document = venu_d_un_dossier_ferme(temp.path());
        let droits = Droits::lire(&document).unwrap();
        let tenu = fs::File::options()
            .read(true)
            .share_mode(3)
            .open(&document)
            .unwrap();
        assert!(ecrire_document(&document, b"apres").is_err());
        drop(tenu);
        assert_eq!(fs::read_to_string(&document).unwrap(), "avant");
        assert_eq!(
            Droits::lire(&document).unwrap(),
            droits,
            "{}",
            icacls(&document, &[])
        );
    }

    #[test]
    fn un_lien_symbolique_reste_un_lien() {
        let temp = tempfile::tempdir().unwrap();
        let (document, lien) = (temp.path().join("notes.md"), temp.path().join("lien.md"));
        fs::write(&document, "avant").unwrap();
        // Windows ne laisse créer un lien qu'à un administrateur, ou en mode développeur : c'est le cas de la CI.
        if std::os::windows::fs::symlink_file(&document, &lien).is_err() {
            eprintln!("sans le droit de créer un lien symbolique, rien n'est essayé");
            return;
        }
        ecrire_document(&lien, "après".as_bytes()).unwrap();
        assert!(fs::symlink_metadata(&lien).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(noms(temp.path()), ["lien.md", "notes.md"]);
    }

    /// Un dossier où l'on modifie sans pouvoir changer les droits, propriétaire compris : ce que donne aussi un partage
    /// en « Modifier ».
    fn dossier_sans_droit_sur_les_droits(racine: &Path) -> PathBuf {
        let dossier = racine.join("partage");
        fs::create_dir(&dossier).unwrap();
        icacls(&dossier, &["/inheritance:r", "/grant:r", "*S-1-3-4:(OI)(CI)M"]);
        dossier
    }

    #[test]
    fn un_dossier_en_modifier_seulement_garde_ses_documents_modifiables() {
        let temp = tempfile::tempdir().unwrap();
        let document = dossier_sans_droit_sur_les_droits(temp.path()).join("notes.md");
        fs::write(&document, "avant").unwrap();
        let droits = icacls(&document, &[]);
        ecrire_document(&document, "après".as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(icacls(&document, &[]), droits);
        assert_eq!(noms(document.parent().unwrap()), ["notes.md"]);
    }

    #[test]
    fn des_droits_impossibles_a_garder_arretent_l_ecriture() {
        let temp = tempfile::tempdir().unwrap();
        let ailleurs = temp.path().join("notes.md");
        creer(&ailleurs, "avant");
        let dossier = dossier_sans_droit_sur_les_droits(temp.path());
        // Déplacé, le document garde ses droits, que ce dossier ne laisse poser sur aucun autre fichier.
        let document = dossier.join("notes.md");
        fs::rename(&ailleurs, &document).unwrap();
        let (propre, droits) = (relever(&document), icacls(&document, &[]));
        match ecrire_document(&document, "après".as_bytes()) {
            Err(e) => {
                assert!(e.to_string().starts_with("garde des droits de"), "{e}");
                assert_eq!(fs::read_to_string(&document).unwrap(), "avant");
                assert_eq!(relever(&document), propre);
            }
            // Un compte qui peut restaurer des fichiers, comme celui de la CI, passe outre le dossier : le document
            // s'écrit, avec les mêmes droits.
            Ok(()) => assert_eq!(fs::read_to_string(&document).unwrap(), "après"),
        }
        assert_eq!(icacls(&document, &[]), droits);
        assert_eq!(noms(&dossier), ["notes.md"]);
    }

    #[test]
    fn le_provisoire_a_les_droits_du_document_avant_son_contenu() {
        let temp = tempfile::tempdir().unwrap();
        let (document, provisoire) = (temp.path().join("notes.md"), temp.path().join("provisoire"));
        creer(&document, "avant");
        let options = &mut fs::File::options();
        let (_, _fichier) = creer_neuf([provisoire.clone()], options.share_mode(0)).unwrap();
        donner_les_droits(&document, &provisoire).unwrap();
        assert_eq!(
            Droits::lire(&provisoire).unwrap(),
            Droits::lire(&document).unwrap()
        );
    }

    #[test]
    fn un_remplacement_que_windows_ne_sait_ou_ne_peut_pas_faire_devient_un_renommage() {
        for code in INCONNU.into_iter().chain([ERROR_UNABLE_TO_REMOVE_REPLACED]) {
            let temp = tempfile::tempdir().unwrap();
            let [document, provisoire, ancien] = en_place(temp.path());
            mettre_en_place(&document, &provisoire, &ancien, || Err(echec(code))).unwrap();
            assert_eq!(fs::read_to_string(&document).unwrap(), "après");
            assert_eq!(noms(temp.path()), ["notes.md"]);
        }
    }

    #[test]
    fn un_remplacement_arrete_en_chemin_remet_le_document_puis_finit_par_un_renommage() {
        let temp = tempfile::tempdir().unwrap();
        let [document, provisoire, ancien] = en_place(temp.path());
        let arrete = || {
            fs::rename(&document, &ancien)?;
            Err(echec(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2))
        };
        // Le provisoire est tenu : le renommage échoue lui aussi, et l'ancien document est revenu à sa place.
        let tenu = fs::File::options()
            .read(true)
            .share_mode(3)
            .open(&provisoire)
            .unwrap();
        assert!(mettre_en_place(&document, &provisoire, &ancien, arrete).is_err());
        assert_eq!(fs::read_to_string(&document).unwrap(), "avant");
        assert_eq!(noms(temp.path()), ["notes.md", "provisoire"]);
        drop(tenu);
        mettre_en_place(&document, &provisoire, &ancien, arrete).unwrap();
        assert_eq!(fs::read_to_string(&document).unwrap(), "après");
        assert_eq!(noms(temp.path()), ["notes.md"]);
    }

    #[test]
    fn un_remplacement_arrete_ne_perd_rien_si_un_autre_programme_a_pris_la_place() {
        let temp = tempfile::tempdir().unwrap();
        let [document, provisoire, ancien] = en_place(temp.path());
        let arrete = || {
            fs::rename(&document, &ancien)?;
            fs::write(&document, "à un autre")?;
            Err(echec(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2))
        };
        let erreur = mettre_en_place(&document, &provisoire, &ancien, arrete).unwrap_err();
        assert!(erreur.to_string().contains("ancien contenu est dans"), "{erreur}");
        assert_eq!(fs::read_to_string(&document).unwrap(), "à un autre");
        assert_eq!(fs::read_to_string(&ancien).unwrap(), "avant");
    }
}

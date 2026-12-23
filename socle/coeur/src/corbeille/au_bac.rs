//! Le module contre la vraie corbeille de Windows. Ces essais en changent les réglages : ils ne se jouent que dans Windows
//! Sandbox (le « bac »), et s'arrêtent ailleurs avant d'avoir touché à quoi que ce soit.
//!
//! Compile-les ainsi, pour un exe qui ne demande rien au bac, puis lances-y chaque essai dans son propre processus
//! (`--ignored --exact <nom> --nocapture`). `ARIA_SECOND_DISQUE` y nomme un disque où rien n'a encore été jeté, et
//! `ARIA_DOSSIER_PARTAGE` un dossier partagé par l'hôte ; sans elles, ces deux cas sont sautés.
//!
//! ```powershell
//! $env:RUSTFLAGS = '-C target-feature=+crt-static'
//! cargo test --locked --features corbeille --lib --no-run
//! ```

use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

use super::systeme::{COUPEE, DEFINITIF, EXPLORATEUR, Explorateur, LIMITEE, STRATEGIES, Volume};
use super::*;

const MO: usize = 1024 * 1024;

/// Un dossier neuf sur le disque du bac, sa corbeille vidée et remise à des réglages ordinaires.
fn bac(nom: &str) -> PathBuf {
    bac_de(nom, 10_000)
}

/// Pareil, avec une corbeille de `mo` Mo : réglée avant que ce processus ne parle à la corbeille, car Windows peut garder
/// en mémoire ce qu'il en a lu.
fn bac_de(nom: &str, mo: u32) -> PathBuf {
    assert_eq!(
        std::env::var("USERNAME").as_deref(),
        Ok("WDAGUtilityAccount"),
        "cet essai change la corbeille : joue-le dans Windows Sandbox"
    );
    // Les mesures affichées commencent ainsi sur leur propre ligne.
    println!();
    regler("MaxCapacity", mo);
    regler("NukeOnDelete", 0);
    for strategie in ["NoRecycleFiles", "RecycleBinSize"] {
        imposer(strategie, None);
    }
    let dossier = PathBuf::from(r"C:\essai-corbeille").join(nom);
    let _ = fs::remove_dir_all(&dossier);
    fs::create_dir_all(&dossier).unwrap();
    // Dans un autre processus, pour la même raison.
    let videe = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Clear-RecycleBin -Force -ErrorAction SilentlyContinue",
        ])
        .output();
    assert!(videe.is_ok(), "{videe:?}");
    dossier
}

fn place(chemin: &Path) -> Result<Place, String> {
    Explorateur::default().place(chemin)
}

fn reglages_du_disque() -> String {
    let volume = Volume::de(Path::new(r"C:\essai-corbeille")).unwrap();
    format!(r"{EXPLORATEUR}\BitBucket\Volume\{}", volume.identifiant)
}

fn regler(nom: &str, valeur: u32) {
    let (cle, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(reglages_du_disque())
        .unwrap();
    cle.set_value(nom, &valeur).unwrap();
}

fn imposer(nom: &str, valeur: Option<u32>) {
    let (cle, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(STRATEGIES, KEY_READ | KEY_WRITE)
        .unwrap();
    match valeur {
        Some(valeur) => cle.set_value(nom, &valeur).unwrap(),
        None => {
            let _ = cle.delete_value(nom);
        }
    }
}

fn poser(dossier: &Path, nom: &str, taille: usize) -> PathBuf {
    let fichier = dossier.join(nom);
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    fs::write(&fichier, vec![b'a'; taille]).unwrap();
    fichier
}

/// L'élément gardé par la corbeille pour ce chemin, lu sur le disque : Windows y note l'origine à côté du contenu.
fn garde(chemin: &Path) -> Option<PathBuf> {
    let disque = chemin.ancestors().last().unwrap();
    let voulu = chemin.display().to_string();
    let corbeilles = fs::read_dir(disque.join("$Recycle.Bin")).ok()?;
    let notes = corbeilles
        .flatten()
        .filter_map(|corbeille| fs::read_dir(corbeille.path()).ok())
        .flat_map(|contenu| contenu.flatten().map(|entree| entree.path()));
    notes.into_iter().find_map(|note| {
        let suite = note
            .file_name()?
            .to_str()?
            .strip_prefix("$I")
            .map(str::to_owned)?;
        // Version 2 : 28 octets d'en-tête, puis le chemin d'origine en UTF-16, fini par un zéro.
        let mots: Vec<u16> = fs::read(&note)
            .ok()?
            .get(28..)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|deux| u16::from_le_bytes(*deux))
            .take_while(|mot| *mot != 0)
            .collect();
        (String::from_utf16_lossy(&mots) == voulu).then(|| note.with_file_name(format!("$R{suite}")))
    })
}

fn envoi(chemin: &Path) -> Issue {
    envoyer_un(chemin, &mut Explorateur::default())
}

/// La garde seule, comme si les vérifications n'avaient rien vu.
struct SansVerifier(Explorateur);

impl Corbeille for SansVerifier {
    fn place(&mut self, _: &Path) -> Result<Place, String> {
        Ok(Place {
            capacite: u64::MAX,
            libre: u64::MAX,
        })
    }

    fn deposer(&mut self, chemin: &Path, poids: u64) -> Result<(), String> {
        self.0.deposer(chemin, poids)
    }
}

fn sans_verifier(chemin: &Path) -> Issue {
    envoyer_un(chemin, &mut SansVerifier(Explorateur::default()))
}

/// Pareil sur un autre fil, quand Windows peut poser une question : rien n'arrive tant que personne ne répond.
fn sans_verifier_a_part(chemin: &Path) -> Receiver<Issue> {
    let (dire, ecouter) = mpsc::channel();
    let chemin = chemin.to_path_buf();
    std::thread::spawn(move || dire.send(sans_verifier(&chemin)));
    ecouter
}

/// Répond « Non » à la question que Windows pose dans une fenêtre de ce processus.
#[allow(unsafe_code)]
fn repondre_non() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetClassNameW, GetWindowThreadProcessId, IDNO, IsWindowVisible, PostMessageW,
        WM_CLOSE, WM_COMMAND, WM_USER,
    };
    use windows::core::PCWSTR;
    /// `TDM_CLICK_BUTTON` : le clic d'un bouton dans un dialogue de la nouvelle forme.
    const CLIC: u32 = WM_USER + 102;
    let non = WPARAM(usize::try_from(IDNO.0).unwrap());
    let mut fenetre = None;
    // SAFETY : ces appels ne reçoivent que des fenêtres rendues par Windows et des tampons qui vivent pendant l'appel ; une
    // fenêtre fermée entre-temps rend une erreur.
    while let Ok(suivante) = unsafe { FindWindowExW(None, fenetre, PCWSTR::null(), PCWSTR::null()) } {
        fenetre = Some(suivante);
        let (mut processus, mut classe) = (0, [0u16; 64]);
        // SAFETY : comme ci-dessus.
        unsafe { GetWindowThreadProcessId(suivante, Some(&raw mut processus)) };
        // SAFETY : comme ci-dessus.
        if processus != std::process::id() || !unsafe { IsWindowVisible(suivante) }.as_bool() {
            continue;
        }
        // SAFETY : comme ci-dessus.
        let lus = unsafe { GetClassNameW(suivante, &mut classe) };
        println!(
            "  question dans une fenêtre {}",
            String::from_utf16_lossy(&classe[..usize::try_from(lus).unwrap()])
        );
        for (message, bouton) in [(CLIC, non), (WM_COMMAND, non), (WM_CLOSE, WPARAM(0))] {
            // SAFETY : comme ci-dessus.
            let _ = unsafe { PostMessageW(Some(suivante), message, bouton, LPARAM(0)) };
        }
    }
}

/// Lesquels sont encore dans la corbeille, après ce délai : Windows y fait de la place un peu plus tard.
fn gardes_apres<const N: usize>(secondes: u64, chemins: [&PathBuf; N]) -> [bool; N] {
    std::thread::sleep(Duration::from_secs(secondes));
    chemins.map(|chemin| garde(chemin).is_some_and(|garde| garde.exists()))
}

fn refus(raison: &str) -> Issue {
    Issue::Refuse(raison.to_owned())
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_fichier_part_et_garde_son_contenu() {
    let dossier = bac("fichier");
    for nom in ["notes.txt", "été 🌧 [1].txt", "sans-extension", ".cache"] {
        let fichier = poser(&dossier, nom, 1000);
        assert_eq!(envoi(&fichier), Issue::EnCorbeille, "{nom}");
        assert!(absent(&fichier), "{nom}");
        assert_eq!(fs::read(garde(&fichier).unwrap()).unwrap().len(), 1000, "{nom}");
    }
    // Un chemin complet au sens de Windows, tel que le rend `canonicalize`.
    let fichier = poser(&dossier, "verbatim.txt", 10);
    assert_eq!(envoi(&fs::canonicalize(&fichier).unwrap()), Issue::EnCorbeille);
    assert!(garde(&fichier).is_some());
    // Vide, en lecture seule, caché ou du système : il part sans rien demander.
    let fichier = poser(&dossier, "protege.txt", 0);
    let fait = Command::new("attrib")
        .args(["+r", "+h", "+s"])
        .arg(&fichier)
        .status();
    assert!(fait.unwrap().success());
    assert_eq!(envoi(&fichier), Issue::EnCorbeille);
    assert!(garde(&fichier).is_some());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_dossier_part_en_un_seul_morceau() {
    let dossier = bac("dossier");
    let photos = dossier.join("photos");
    for nom in ["a.jpg", r"2025\b.jpg", r"2025\mai\c.jpg"] {
        poser(&photos, nom, 100);
    }
    fs::create_dir_all(photos.join("vide")).unwrap();
    assert_eq!(envoi(&photos), Issue::EnCorbeille);
    assert!(absent(&photos));
    let gardes = garde(&photos).unwrap();
    assert_eq!(fs::read(gardes.join(r"2025\mai\c.jpg")).unwrap().len(), 100);
    assert!(gardes.join("vide").is_dir());
    assert!(garde(&photos.join("a.jpg")).is_none());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn une_page_web_part_sans_son_dossier() {
    let dossier = bac("page");
    let page = poser(&dossier, "page.htm", 100);
    let image = poser(&dossier, r"page_files\image.png", 100);
    assert_eq!(envoi(&page), Issue::EnCorbeille);
    assert!(garde(&page).is_some());
    assert!(image.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_lien_part_sans_sa_cible() {
    let dossier = bac("lien");
    let gros = poser(&dossier, r"cible\gros.bin", 100);
    let lien = dossier.join("lien");
    let fait = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien)
        .arg(dossier.join("cible"))
        .output();
    assert!(fait.unwrap().status.success());
    let issue = envoi(&lien);
    println!("  lien seul : {issue:?}");
    assert_ne!(issue, Issue::Perdu);
    assert!(gros.exists());
    // Un dossier qui contient un lien.
    let sac = dossier.join("sac");
    poser(&sac, "a.txt", 10);
    let fait = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(sac.join("lien"))
        .arg(dossier.join("cible"))
        .output();
    assert!(fait.unwrap().status.success());
    let issue = envoi(&sac);
    println!("  dossier avec un lien : {issue:?}");
    assert_ne!(issue, Issue::Perdu);
    assert!(gros.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_element_ouvert_reste_en_entier() {
    let dossier = bac("ouvert");
    let sac = dossier.join("sac");
    let noms = ["a.txt", "b.txt", r"dessous\c.txt", "z.txt"];
    for nom in noms {
        poser(&sac, nom, 10);
    }
    // Lecture partagée, sans droit de le supprimer : le cas courant d'un document ouvert.
    let ouvrir = |nom: &str| {
        fs::File::options()
            .read(true)
            .share_mode(1)
            .open(sac.join(nom))
            .unwrap()
    };
    let tenu = ouvrir("b.txt");
    assert_eq!(envoi(&sac.join("b.txt")), refus(OUVERT));
    assert_eq!(envoi(&sac), refus(OUVERT_DEDANS));
    drop(tenu);
    let tenu = ouvrir(r"dessous\c.txt");
    assert_eq!(envoi(&sac), refus(OUVERT_DEDANS));
    drop(tenu);
    for nom in noms {
        assert!(sac.join(nom).exists(), "{nom}");
        assert!(garde(&sac.join(nom)).is_none(), "{nom}");
    }
    assert_eq!(envoi(&sac), Issue::EnCorbeille);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn corbeille_coupee() {
    let dossier = bac("coupee");
    let fichier = poser(&dossier, "notes.txt", 10);
    regler("NukeOnDelete", 1);
    assert_eq!(envoi(&fichier), refus(COUPEE));
    let issue = sans_verifier(&fichier);
    println!("  garde seule : {issue:?}");
    assert_eq!(issue, refus(DEFINITIF));
    assert!(fichier.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn corbeille_coupee_par_une_strategie() {
    let dossier = bac("strategie");
    let fichier = poser(&dossier, "notes.txt", 10);
    imposer("NoRecycleFiles", Some(1));
    assert_eq!(envoi(&fichier), refus(COUPEE));
    let issue = sans_verifier(&fichier);
    println!("  garde seule : {issue:?}");
    assert_eq!(issue, refus(DEFINITIF));
    assert!(fichier.exists());
    imposer("NoRecycleFiles", None);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn taille_fixee_par_une_strategie() {
    let dossier = bac("taille-imposee");
    let fichier = poser(&dossier, "gros.bin", 40 * MO);
    imposer("RecycleBinSize", Some(0));
    assert_eq!(envoi(&fichier), refus(LIMITEE));
    assert!(fichier.exists());
    imposer("RecycleBinSize", None);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_element_trop_gros_reste() {
    let dossier = bac_de("gros", 5);
    let gros = poser(&dossier, "gros.bin", 40 * MO);
    assert_eq!(envoi(&gros), refus(TROP_GROS));
    assert!(gros.exists());
    let sac = dossier.join("sac");
    for i in 0..10 {
        poser(&sac, &format!("{i}.bin"), MO);
    }
    assert_eq!(envoi(&sac), refus(TROP_GROS));
    let issue = sans_verifier(&sac);
    println!("  dossier trop gros, garde seule : {issue:?}");
    assert_eq!(issue, refus(DEFINITIF));
    for i in 0..10 {
        assert!(sac.join(format!("{i}.bin")).exists());
    }
    let petit = poser(&dossier, "petit.bin", MO);
    assert_eq!(envoi(&petit), Issue::EnCorbeille);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn windows_demande_avant_d_effacer_un_fichier_trop_gros() {
    let dossier = bac_de("question", 5);
    let gros = poser(&dossier, "gros.bin", 40 * MO);
    // La garde ne le voit pas trop gros. Sans `FOF_WANTNUKEWARNING`, Windows l'effacerait sans rien dire.
    let reponse = sans_verifier_a_part(&gros);
    assert!(
        reponse.recv_timeout(Duration::from_secs(5)).is_err(),
        "Windows n'a rien demandé"
    );
    assert!(gros.exists());
    repondre_non();
    assert_eq!(
        reponse.recv_timeout(Duration::from_secs(20)),
        Ok(refus("Windows ne l'a pas déplacé"))
    );
    assert!(gros.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn une_corbeille_pleine_ne_perd_rien() {
    let dossier = bac_de("pleine", 5);
    println!("  corbeille vidée : {:?}", place(&dossier));
    let [un, deux, trois] = ["un.bin", "deux.bin", "trois.bin"].map(|nom| poser(&dossier, nom, 2 * MO));
    assert_eq!(envoi(&un), Issue::EnCorbeille);
    assert_eq!(envoi(&deux), Issue::EnCorbeille);
    let reste = place(&dossier);
    println!("  4 Mo sur 5 : {reste:?}");
    assert_eq!(envoi(&trois), refus(PLEINE));
    assert!(trois.exists() && garde(&un).is_some() && garde(&deux).is_some());
    let petit = poser(&dossier, "petit.bin", MO / 2);
    assert_eq!(envoi(&petit), Issue::EnCorbeille);
    assert_eq!(gardes_apres(10, [&un, &deux, &petit]), [true; 3]);
    // Ce que Windows fait sans cette vérification : il efface le plus ancien, au moment qu'il choisit.
    assert_eq!(sans_verifier(&trois), Issue::EnCorbeille);
    let parti = (1..=50).find(|_| gardes_apres(1, [&un]) == [false]);
    println!("  sans la vérification, le plus ancien est effacé après : {parti:?} s");
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn beaucoup_de_petits_fichiers_ne_chassent_rien() {
    let dossier = bac_de("petits", 5);
    let sac = |nom: &str| {
        let sac = dossier.join(nom);
        for i in 0..900 {
            poser(&sac, &format!("{i}.txt"), 1000);
        }
        sac
    };
    // 0,9 Mo de contenu chacun, et 3,5 Mo sur le disque : Windows ne compte que le contenu.
    let sacs = ["un", "deux", "trois"].map(sac);
    for sac in &sacs {
        assert_eq!(envoi(sac), Issue::EnCorbeille);
    }
    let reste = place(&dossier).unwrap();
    assert_eq!(reste.capacite - reste.libre, 3 * 900 * 1000);
    let [un, deux, trois] = &sacs;
    assert_eq!(gardes_apres(10, [un, deux, trois]), [true; 3]);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_reglage_change_pendant_que_l_appli_tourne() {
    let dossier = bac_de("reglage-change", 5);
    assert_eq!(envoi(&poser(&dossier, "petit.bin", MO)), Issue::EnCorbeille);
    // Agrandie : ce que le registre dit maintenant doit être ce que Windows fait.
    regler("MaxCapacity", 10_000);
    let issue = envoi(&poser(&dossier, "gros-1.bin", 40 * MO));
    println!("  corbeille agrandie de 5 Mo à 10 Go : {issue:?}");
    let agrandie = issue;
    regler("MaxCapacity", 5);
    let gros = poser(&dossier, "gros-2.bin", 40 * MO);
    assert_eq!(envoi(&gros), refus(TROP_GROS));
    assert!(gros.exists());
    regler("MaxCapacity", 10_000);
    regler("NukeOnDelete", 1);
    let fichier = poser(&dossier, "coupee.txt", 10);
    let issue = sans_verifier(&fichier);
    println!("  corbeille coupée en cours de route, garde seule : {issue:?}");
    regler("NukeOnDelete", 0);
    let rouverte = envoi(&poser(&dossier, "rouverte.txt", 10));
    println!("  corbeille rouverte : {rouverte:?}");
    assert_ne!(agrandie, Issue::Perdu);
    assert_ne!(issue, Issue::Perdu);
    assert_ne!(rouverte, Issue::Perdu);
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_dossier_reseau_est_refuse() {
    let dossier = bac("reseau");
    let fichier = poser(&dossier, "notes.txt", 10);
    let reseau = Path::new(r"\\localhost\C$\essai-corbeille\reseau\notes.txt");
    assert!(reseau.exists(), "le partage d'administration ne répond pas");
    assert_eq!(envoi(reseau), refus(RESEAU));
    let depose = Explorateur::default().deposer(reseau, 10);
    println!("  garde seule : {depose:?}");
    assert!(depose.is_err());
    assert!(fichier.exists());
    // Par une lettre de lecteur : le vrai chemin reste celui du réseau.
    let lettre = Command::new("net")
        .args(["use", "Y:", r"\\localhost\C$"])
        .output()
        .unwrap();
    println!("  net use : {}", lettre.status);
    if lettre.status.success() {
        assert_eq!(
            envoi(Path::new(r"Y:\essai-corbeille\reseau\notes.txt")),
            refus(RESEAU)
        );
        let _ = Command::new("net").args(["use", "Y:", "/delete", "/y"]).output();
    }
    // Un lecteur `subst` montre un dossier du disque : l'élément part à son vrai chemin.
    let fait = Command::new("subst").arg("X:").arg(&dossier).status().unwrap();
    assert!(fait.success());
    assert_eq!(envoi(Path::new(r"X:\notes.txt")), Issue::EnCorbeille);
    let _ = Command::new("subst").args(["X:", "/d"]).status();
    assert!(garde(&fichier).is_some());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_dossier_partage_par_l_hote_ne_perd_rien() {
    let _ = bac("partage");
    let Some(partage) = std::env::var_os("ARIA_DOSSIER_PARTAGE").map(PathBuf::from) else {
        println!("  pas de dossier partagé");
        return;
    };
    let fichier = poser(&partage, "partage.txt", 10);
    let issue = envoi(&fichier);
    println!("  dossier partagé par l'hôte : {issue:?}");
    match issue {
        Issue::EnCorbeille => assert_eq!(fs::read(garde(&fichier).unwrap()).unwrap().len(), 10),
        Issue::Refuse(_) => assert!(fichier.exists()),
        Issue::Perdu => panic!("perdu"),
    }
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_chemin_tres_long_ne_se_perd_pas() {
    let dossier = bac("long");
    let mut profond = dossier.clone();
    while profond.as_os_str().len() < 300 {
        profond.push("a".repeat(40));
    }
    let fichier = poser(&profond, "notes.txt", 10);
    let issue = envoi(&fichier);
    println!("  fichier à {} caractères : {issue:?}", fichier.as_os_str().len());
    assert_ne!(issue, Issue::Perdu);
    assert!(issue == Issue::EnCorbeille || fichier.exists());
    // Le dossier du haut a un chemin court, son contenu un chemin trop long.
    let haut = dossier.join("a".repeat(40));
    let issue = envoi(&haut);
    println!("  dossier au contenu trop long : {issue:?}");
    assert_ne!(issue, Issue::Perdu);
    assert!(issue == Issue::EnCorbeille || haut.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_element_de_la_corbeille_est_refuse() {
    let dossier = bac("deja");
    let fichier = poser(&dossier, "notes.txt", 10);
    assert_eq!(envoi(&fichier), Issue::EnCorbeille);
    let dedans = garde(&fichier).unwrap();
    assert_eq!(envoi(&dedans), refus(DEJA));
    println!(
        "  garde seule : {:?}",
        Explorateur::default().deposer(&dedans, 10)
    );
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_disque_dont_la_corbeille_n_a_jamais_servi() {
    let dossier = bac("jamais-servie");
    RegKey::predef(HKEY_CURRENT_USER)
        .delete_subkey_all(reglages_du_disque())
        .unwrap();
    let fichier = poser(&dossier, "notes.txt", 10);
    println!("  réglages effacés, place : {:?}", place(&fichier));
    let issue = envoi(&fichier);
    println!("  envoi : {issue:?}");
    assert_ne!(issue, Issue::Perdu);
    // Un vrai second disque, que le script du bac a pu créer.
    let Some(disque) = std::env::var_os("ARIA_SECOND_DISQUE").map(PathBuf::from) else {
        println!("  pas de second disque dans le bac");
        return;
    };
    let fichier = poser(&disque.join("essai"), "notes.txt", 10);
    println!("  second disque, place : {:?}", place(&fichier));
    let issue = envoi(&fichier);
    println!("  second disque, envoi : {issue:?}");
    assert_ne!(issue, Issue::Perdu);
    assert_eq!(issue == Issue::EnCorbeille, garde(&fichier).is_some());
    assert!(issue == Issue::EnCorbeille || fichier.exists());
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn un_refus_n_arrete_pas_les_suivants() {
    let dossier = bac("plusieurs");
    let donnees = Dossier::a(dossier.join(".Aria-Essai"));
    donnees.preparer().unwrap();
    let (un, tenu, deux) = (
        poser(&dossier, "un.txt", 10),
        poser(&dossier, "tenu.txt", 10),
        poser(&dossier, "deux.txt", 10),
    );
    let ouvert = fs::File::options().read(true).share_mode(1).open(&tenu).unwrap();
    let chemins = [un.clone(), dossier.join("absent.txt"), tenu.clone(), deux.clone()];
    let issues: Vec<Issue> = envoyer(&donnees, &chemins)
        .into_iter()
        .map(|envoi| envoi.issue)
        .collect();
    drop(ouvert);
    assert_eq!(
        issues,
        [
            Issue::EnCorbeille,
            refus("il n'est plus là"),
            refus(OUVERT),
            Issue::EnCorbeille
        ]
    );
    assert!(garde(&un).is_some() && garde(&deux).is_some() && tenu.exists());
    let bilans: Vec<String> = journal::lire(&donnees).into_iter().map(|o| o.bilan).collect();
    assert_eq!(
        bilans,
        ["2 éléments envoyés à la corbeille, 2 resté(s) à leur place"]
    );
}

#[test]
#[ignore = "dans Windows Sandbox seulement"]
fn le_temps_que_ca_prend() {
    let dossier = bac("temps");
    let sac = dossier.join("sac");
    for i in 0..5000 {
        poser(&sac, &format!(r"{}\{i}.txt", i % 50), 100);
    }
    let debut = Instant::now();
    assert_eq!(envoi(&sac), Issue::EnCorbeille);
    println!(
        "  un dossier de 5 000 fichiers : {} ms",
        debut.elapsed().as_millis()
    );
    let donnees = Dossier::a(dossier.join(".Aria-Essai"));
    donnees.preparer().unwrap();
    let fichiers: Vec<PathBuf> = (0..300)
        .map(|i| poser(&dossier, &format!("{i}.txt"), 100))
        .collect();
    let debut = Instant::now();
    let envois = envoyer(&donnees, &fichiers);
    println!("  un lot de 300 fichiers : {} ms", debut.elapsed().as_millis());
    assert!(envois.iter().all(|envoi| envoi.issue == Issue::EnCorbeille));
    let debut = Instant::now();
    let reste = place(&dossier).unwrap();
    println!(
        "  place d'une corbeille de 301 éléments : {} ms, {reste:?}",
        debut.elapsed().as_millis()
    );
}

// Prépare la compilation Tauri : icône et version dans l'exe, et une autorisation par commande. Une commande absente
// de ces listes n'est pas appelable depuis l'interface, même si le code Rust l'expose.
//
// Les commandes du socle viennent du socle lui-même (DEP_ARIA_COEUR_COMMANDES, publiée par son build.rs) : l'appli
// ne liste que les siennes.

/// Droits administrateur « en permanence » (docs/FICHE.md, décision 0017) : à passer à `true`, avec
/// `.elevee_en_permanence()` dans main.rs. L'exe publié porte alors `administrateur.manifest` ; compilé en
/// développement, il tourne sans droits, comme toute appli.
const ELEVEE_EN_PERMANENCE: bool = false;

/// Les commandes de l'appli (main.rs, `generate_handler!`). Le préfixe `socle_` est réservé à celles du socle.
const COMMANDES_APPLI: &[&str] = &["mesurer_disque", "essayer_tache_longue"];

fn main() {
    let socle = std::env::var("DEP_ARIA_COEUR_COMMANDES").unwrap_or_default();
    let mut commandes: Vec<&'static str> = socle
        .split(',')
        .filter(|c| !c.is_empty())
        .map(|c| &*c.to_owned().leak())
        .collect();
    if commandes.is_empty() {
        // Un script de build signale son échec en s'arrêtant : cargo affiche le message.
        panic!("le socle (aria-coeur) n'a pas publié ses commandes");
    }
    commandes.extend_from_slice(COMMANDES_APPLI);
    let commandes = tauri_build::AppManifest::new().commands(commandes.leak());
    let mut attributs = tauri_build::Attributes::new().app_manifest(commandes);
    println!("cargo:rerun-if-changed=administrateur.manifest");
    if ELEVEE_EN_PERMANENCE && std::env::var("PROFILE").is_ok_and(|p| p == "release") {
        let manifeste = include_str!("administrateur.manifest");
        // Un accent, même dans un commentaire, s'y encode mal : Windows refuserait de lancer l'exe.
        assert!(manifeste.is_ascii(), "administrateur.manifest : aucun accent");
        let fenetre = tauri_build::WindowsAttributes::new().app_manifest(manifeste);
        attributs = attributs.windows_attributes(fenetre);
    }
    // Les bibliothèques de Windows se chargent depuis System32 : un fichier posé à côté de l'exe n'en prend pas la place.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        // Celles-ci en entraînent d'autres, que l'option ne couvre pas : elles attendent que le socle ait protégé le
        // lancement d'une appli élevée (`elevee_en_permanence`).
        if ELEVEE_EN_PERMANENCE {
            for nom in ["comctl32", "crypt32", "dwmapi", "secur32"] {
                println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{nom}.dll");
            }
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
    }
    if let Err(erreur) = tauri_build::try_build(attributs) {
        panic!("préparation de Tauri impossible : {erreur:#}");
    }
}

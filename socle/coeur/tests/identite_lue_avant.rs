//! L'identité lue avant d'être définie, dans son propre exécutable de test : elle se définit une seule fois par
//! processus, et les tests du socle gardent l'identité « Essai ».

use aria_coeur::Dossier;
use aria_coeur::identite::{self, Identite};
#[cfg(windows)]
use aria_coeur::secrets::{Dpapi, Protection};

const ATLAS: Identite = Identite {
    nom: "Atlas",
    promesse: "Une appli d'essai.",
    version: "1.0.0",
    en_fond: false,
};

#[test]
fn lire_l_identite_avant_de_la_definir_ne_gene_que_le_lancement() {
    // Des lectures cachées dans d'autres appels : le `User-Agent` du client HTTPS, puis le dossier de données.
    #[cfg(feature = "http")]
    let _ = aria_coeur::http::configuration();
    let trop_tot = Dossier::du_profil().unwrap();
    assert!(trop_tot.racine().ends_with(".Aria-Essai"));
    assert!(!identite::est_definie());

    identite::definir(ATLAS).unwrap();
    assert!(identite::est_definie());
    assert_eq!(identite::identite(), ATLAS);
    assert!(Dossier::du_profil().unwrap().racine().ends_with(".Aria-Atlas"));
    #[cfg(windows)]
    Dpapi.proteger(b"jeton").unwrap();

    // Un test s'en contente. L'appli, elle, a pu garder `.Aria-Essai` : `fenetre::lancer` refuse, et dit quoi faire.
    let refus = identite::verifier_definie_d_abord().unwrap_err();
    assert!(refus.contains("identite::definir"), "{refus}");
}

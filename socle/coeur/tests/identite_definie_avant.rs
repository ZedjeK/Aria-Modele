//! L'identité définie au tout début de `main`, avant de se servir du socle, puis de nouveau par `fenetre::lancer` :
//! dans son propre exécutable de test, parce qu'elle vaut pour tout le processus.

use std::fs;

use aria_coeur::Dossier;
use aria_coeur::identite::{self, Identite};
use aria_coeur::installation::{self, Lancement};

const ATLAS: Identite = Identite {
    nom: "Atlas",
    promesse: "Une appli d'essai.",
    version: "1.0.0",
    en_fond: false,
};

#[test]
fn une_identite_definie_d_abord_se_redefinit_a_l_identique() {
    let temp = tempfile::tempdir().unwrap();
    let dossier = Dossier::a(temp.path().join(".Aria-Atlas"));
    let zip = temp.path().join("zip");
    fs::create_dir_all(&zip).unwrap();
    fs::write(zip.join("Aria-Atlas.exe"), "exe").unwrap();
    fs::write(zip.join(installation::LISTE), "Aria-Atlas.exe\n").unwrap();

    // Ce que fait `main` : définir, se servir du socle, puis `fenetre::lancer`, qui définit la même identité.
    identite::definir(ATLAS).unwrap();
    assert_eq!(
        installation::lancement(&zip.join("Aria-Atlas.exe"), &dossier, None),
        Lancement::AInstaller
    );
    identite::definir(ATLAS).unwrap();
    identite::verifier_definie_d_abord().unwrap();

    // Une autre identité reste refusée, et l'erreur nomme celle qui est en place.
    for autre in [
        Identite {
            nom: "Boussole",
            ..ATLAS
        },
        Identite {
            version: "2.0.0",
            ..ATLAS
        },
        Identite {
            en_fond: true,
            ..ATLAS
        },
    ] {
        let refus = identite::definir(autre).unwrap_err();
        assert!(refus.contains("Aria Atlas 1.0.0"), "{refus}");
    }
    assert_eq!(identite::identite(), ATLAS);
}

//! Les réglages déclarés privés, de bout en bout, dans leur propre exécutable de test : la déclaration vaut pour tout
//! le processus, ce qui gênerait les tests du socle s'ils tournaient avec elle.

use aria_coeur::{Dossier, Reglages, journal, reglages};
use serde_json::json;

#[test]
fn le_journal_ne_garde_pas_les_valeurs_des_reglages_prives() {
    let temp = tempfile::tempdir().unwrap();
    let dossier = Dossier::a(temp.path());
    dossier.preparer().unwrap();
    reglages::declarer_prives();
    let mut reglages = Reglages::default();
    reglages.enregistrer(&dossier).unwrap();

    // Une clé à l'intérieur d'un réglage est aussi une donnée de l'utilisateur : seul le nom du réglage sort.
    reglages
        .appli
        .insert("favoris".to_owned(), json!({ "exemple.test": "PRIVE-9c1d" }));
    reglages.chercher_mises_a_jour = false;
    reglages.enregistrer(&dossier).unwrap();
    reglages
        .appli
        .insert("favoris".to_owned(), json!({ "autre.test": "PRIVE-4b2e" }));
    reglages.enregistrer(&dossier).unwrap();

    let lignes: Vec<String> = journal::lire(&dossier)
        .into_iter()
        .filter(|o| o.genre == "réglages")
        .map(|o| o.bilan)
        .collect();
    assert_eq!(
        lignes,
        [
            "appli.favoris : (absent) → (masqué) ; chercherMisesAJour : true → false",
            "appli.favoris : (masqué) → (masqué)",
        ]
    );
}

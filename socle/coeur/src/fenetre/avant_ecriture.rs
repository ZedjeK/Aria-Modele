//! Le rappel de l'appli avant la première écriture du socle ([`Appli::avant_ecriture`](super::Appli::avant_ecriture)) :
//! elle garde le dossier de données d'une ancienne version, et en convertit elle-même le journal et les réglages.
//!
//! Il se joue une fois par lancement, juste avant cette écriture : au lancement qui ouvre l'appli, ou quand l'utilisateur
//! accepte l'installation. Les autres lancements (appli déjà ouverte, installation seulement proposée, `--quitter`,
//! WebView2 absent, aperçu du zip, copies élevées, fin de désinstallation) ne convertissent rien. D'ici là, le socle ne
//! remplace pas un journal qu'il ne sait pas lire ([`journal::attendre_la_conversion`]) : il renonce à sa ligne.

use std::sync::{Mutex, PoisonError};

use crate::{Dossier, journal};

/// Ce que l'appli fait des données d'une ancienne version. Une erreur dit pourquoi rien n'a été converti.
pub type Rappel = fn(&Dossier) -> Result<(), String>;

/// Le rappel de ce lancement, tant qu'il reste à jouer.
pub struct AvantEcriture(Mutex<Option<Rappel>>);

impl AvantEcriture {
    /// Retient le rappel de l'appli ; le journal de `dossier` l'attend.
    pub fn new(rappel: Option<Rappel>, dossier: &Dossier) -> Self {
        if rappel.is_some() {
            journal::attendre_la_conversion(dossier);
        }
        Self(Mutex::new(rappel))
    }

    /// Prépare le dossier de données et joue le rappel, s'il y en a un et s'il reste à jouer. À appeler juste avant
    /// d'écrire dans le dossier de données.
    ///
    /// # Errors
    /// L'appli n'a pas pu convertir : rien ne doit s'écrire. Le prochain appel rejoue le rappel.
    pub fn jouer(&self, dossier: &Dossier) -> Result<(), String> {
        let mut a_jouer = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(rappel) = *a_jouer else {
            return Ok(());
        };
        dossier.preparer().map_err(|e| e.to_string())?;
        rappel(dossier).map_err(|raison| {
            format!(
                "Les données d'une version précédente n'ont pas pu être préparées : rien n'a été changé. Ferme \
                 l'ancienne version si elle est ouverte, puis réessaie. Raison : {raison}"
            )
        })?;
        *a_jouer = None;
        journal::conversion_faite(dossier);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// Le journal d'une ancienne version, que le socle ne sait pas lire.
    const ANCIEN: &str = r#"{"format":"v2","lignes":["avant"]}"#;

    /// Le dossier de données d'une ancienne version : son journal, et rien de ce que range le socle.
    fn ancienne_version() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        fs::create_dir_all(dossier.racine()).unwrap();
        fs::write(dossier.journal(), ANCIEN).unwrap();
        (temp, dossier)
    }

    fn journal_en_place(dossier: &Dossier) -> String {
        fs::read_to_string(dossier.journal()).unwrap()
    }

    /// Une appli qui convertit : le journal passe au format du socle, une ligne de plus à chaque passage.
    fn convertir(dossier: &Dossier) -> Result<(), String> {
        // Le dossier de données est prêt : l'appli peut y garder une copie.
        fs::write(dossier.sauvegardes().join("journal-v2.json"), ANCIEN).map_err(|e| e.to_string())?;
        let mut lignes = journal::lire(dossier);
        lignes.push(journal::Operation {
            date: "2026-01-01T00:00:00+01:00".to_owned(),
            genre: "ancienne version".to_owned(),
            bilan: "avant".to_owned(),
            autres: serde_json::Map::new(),
        });
        let texte = serde_json::to_string(&lignes).map_err(|e| e.to_string())?;
        fs::write(dossier.journal(), texte).map_err(|e| e.to_string())
    }

    fn refuser(_: &Dossier) -> Result<(), String> {
        Err("journal.json est ouvert dans un autre programme".to_owned())
    }

    #[test]
    fn le_socle_ecrit_a_la_suite_de_ce_que_l_appli_a_converti() {
        let (_temp, dossier) = ancienne_version();
        let avant = AvantEcriture::new(Some(convertir), &dossier);
        avant.jouer(&dossier).unwrap();
        journal::consigner(&dossier, "lancement", "Aria Essai");
        let bilans: Vec<String> = journal::lire(&dossier).into_iter().map(|o| o.bilan).collect();
        assert_eq!(bilans, ["avant", "Aria Essai"]);
    }

    #[test]
    fn le_rappel_ne_se_joue_qu_une_fois_par_lancement() {
        let (_temp, dossier) = ancienne_version();
        let avant = AvantEcriture::new(Some(convertir), &dossier);
        avant.jouer(&dossier).unwrap();
        // Une installation qui échoue ensuite, puis « Installer » de nouveau.
        avant.jouer(&dossier).unwrap();
        assert_eq!(journal::lire(&dossier).len(), 1);
    }

    #[test]
    fn une_conversion_refusee_dit_pourquoi_et_le_socle_n_ecrit_rien() {
        let (_temp, dossier) = ancienne_version();
        let avant = AvantEcriture::new(Some(refuser), &dossier);
        let refus = avant.jouer(&dossier).unwrap_err();
        assert!(refus.contains("version précédente"), "{refus}");
        assert!(refus.contains("rien n'a été changé"), "{refus}");
        assert!(
            refus.contains("journal.json est ouvert dans un autre programme"),
            "{refus}"
        );
        journal::consigner(&dossier, "lancement", "Aria Essai");
        assert_eq!(journal_en_place(&dossier), ANCIEN);
        // Le rappel reste à jouer : un nouvel essai le rejoue.
        assert!(avant.jouer(&dossier).is_err());
    }

    #[test]
    fn un_lancement_qui_ne_convertit_pas_laisse_le_journal_de_l_ancienne_version() {
        let (_temp, dossier) = ancienne_version();
        // `--quitter`, WebView2 absent, aperçu du zip, ou une panique avant la conversion : le rappel n'est pas joué.
        let _avant = AvantEcriture::new(Some(convertir), &dossier);
        journal::consigner(&dossier, "arrêt", "--quitter");
        assert!(journal::ecrire_si_libre(
            &Mutex::new(()),
            &dossier,
            "plantage",
            "panique"
        ));
        assert_eq!(journal_en_place(&dossier), ANCIEN);
        assert_eq!(fs::read_dir(dossier.racine()).unwrap().count(), 1, "rien à côté");
    }

    #[cfg(windows)]
    #[test]
    fn un_journal_que_l_ancienne_version_tient_ouvert_reste_en_place() {
        use std::os::windows::fs::OpenOptionsExt;

        // FILE_SHARE_DELETE seul : le fichier ne se lit pas, mais il se remplace.
        const REMPLACABLE: u32 = 4;
        let (_temp, dossier) = ancienne_version();
        let _avant = AvantEcriture::new(Some(convertir), &dossier);
        let tenu = fs::OpenOptions::new()
            .read(true)
            .share_mode(REMPLACABLE)
            .open(dossier.journal())
            .unwrap();
        journal::consigner(&dossier, "arrêt", "--quitter");
        drop(tenu);
        assert_eq!(journal_en_place(&dossier), ANCIEN);
    }

    #[test]
    fn un_journal_que_le_socle_sait_lire_continue_sans_attendre_le_rappel() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let _avant = AvantEcriture::new(Some(convertir), &dossier);
        journal::consigner(&dossier, "lancement", "WebView2 absent");
        journal::consigner(&dossier, "arrêt", "--quitter");
        assert_eq!(journal::lire(&dossier).len(), 2);
    }

    #[test]
    fn sans_rappel_rien_ne_change() {
        let (temp, dossier) = ancienne_version();
        let avant = AvantEcriture::new(None, &dossier);
        avant.jouer(&dossier).unwrap();
        assert!(!dossier.sauvegardes().exists(), "rien n'est préparé");
        // Le journal illisible est gardé à côté, et repart de zéro.
        journal::consigner(&dossier, "lancement", "Aria Essai");
        assert_eq!(journal::lire(&dossier).len(), 1);
        let garde = temp.path().join("donnees").join("journal.illisible.json");
        assert_eq!(fs::read_to_string(garde).unwrap(), ANCIEN);
    }
}

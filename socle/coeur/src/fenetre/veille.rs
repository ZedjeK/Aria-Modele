//! Quand chercher une mise à jour : au lancement, puis une fois par jour pour une appli qui reste en fond.
//!
//! Une appli rangée dans son icône peut tourner des jours sans se relancer : cherchée au seul lancement, une version
//! publiée entre-temps n'y serait jamais proposée. Ce module décide du moment et de ce qui va au journal ; la requête et
//! l'annonce sont dans [`mise_a_jour`](super::mise_a_jour).

use std::time::{Duration, SystemTime};

/// Le délai entre deux recherches qui aboutissent.
const DELAI: Duration = Duration::from_secs(24 * 60 * 60);

/// La pause entre deux tours. Elle est plus courte que [`DELAI`] : le PC a pu dormir, et une recherche qui a échoué se
/// refait au tour suivant.
pub(super) const PAUSE: Duration = Duration::from_secs(60 * 60);

/// La mémoire d'un tour à l'autre.
#[derive(Default)]
pub(super) struct Veille {
    /// La dernière recherche qui a abouti.
    aboutie: Option<SystemTime>,
    /// L'échec en cours est déjà au journal : un PC hors ligne une semaine n'y laisse qu'une ligne.
    echec_note: bool,
}

impl Veille {
    /// Un tour : cherche si le moment est venu et si le réglage le permet, et rend la réponse. Le réglage se relit à
    /// chaque fois : coupé ou remis pendant que l'appli tourne, il compte sans la relancer.
    pub(super) fn tour(
        &mut self,
        maintenant: SystemTime,
        permise: impl FnOnce() -> bool,
        demander: impl FnOnce() -> Result<Option<String>, String>,
        noter: impl FnOnce(&str),
    ) -> Option<String> {
        if !self.est_venue(maintenant) || !permise() {
            return None;
        }
        match demander() {
            Ok(reponse) => {
                self.aboutie = Some(maintenant);
                self.echec_note = false;
                reponse
            }
            Err(raison) => {
                if !self.echec_note {
                    noter(&raison);
                }
                self.echec_note = true;
                None
            }
        }
    }

    /// À l'heure de Windows, qui avance pendant la veille du PC. Remise en arrière, elle ne retient pas la recherche.
    fn est_venue(&self, maintenant: SystemTime) -> bool {
        self.aboutie.is_none_or(|aboutie| {
            maintenant
                .duration_since(aboutie)
                .map_or(true, |ecoule| ecoule >= DELAI)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEURE: Duration = PAUSE;

    /// Un tour à cette heure, avec cette réponse : ce qu'il rend, s'il a demandé, et ce qu'il a noté.
    fn tour(
        veille: &mut Veille,
        quand: SystemTime,
        permise: bool,
        reponse: Result<Option<String>, String>,
    ) -> (Option<String>, bool, Option<String>) {
        let (mut demande, mut note) = (false, None);
        let rendu = veille.tour(
            quand,
            || permise,
            || {
                demande = true;
                reponse
            },
            |raison| note = Some(raison.to_owned()),
        );
        (rendu, demande, note)
    }

    fn trouvee() -> Result<Option<String>, String> {
        Ok(Some("version".to_owned()))
    }

    fn coupe() -> Result<Option<String>, String> {
        Err("réseau coupé".to_owned())
    }

    #[test]
    fn elle_cherche_au_lancement_puis_une_fois_par_jour() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        let mut heures = Vec::new();
        for heure in 0..72_u32 {
            let (rendu, demande, _) = tour(&mut veille, depart + HEURE * heure, true, trouvee());
            assert_eq!(rendu.is_some(), demande);
            if demande {
                heures.push(heure);
            }
        }
        assert_eq!(heures, [0, 24, 48]);
    }

    #[test]
    fn apres_une_longue_veille_du_pc_elle_cherche_au_premier_tour() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        assert!(tour(&mut veille, depart, true, trouvee()).1);
        assert!(tour(&mut veille, depart + HEURE * 100, true, trouvee()).1);
    }

    #[test]
    fn un_echec_se_refait_au_tour_suivant_et_ne_se_note_qu_une_fois() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        let echec = tour(&mut veille, depart, true, coupe());
        assert_eq!(echec, (None, true, Some("réseau coupé".to_owned())));
        for heure in 1..5_u32 {
            let (_, demande, note) = tour(&mut veille, depart + HEURE * heure, true, coupe());
            assert!(demande && note.is_none(), "heure {heure}");
        }
        // Le réseau revient : la recherche aboutit. Un échec du lendemain est un nouvel échec.
        assert!(tour(&mut veille, depart + HEURE * 5, true, trouvee()).0.is_some());
        assert!(!tour(&mut veille, depart + HEURE * 6, true, coupe()).1);
        assert!(tour(&mut veille, depart + HEURE * 29, true, coupe()).2.is_some());
    }

    #[test]
    fn le_reglage_coupe_retient_la_requete_et_remis_il_la_rend() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        assert_eq!(tour(&mut veille, depart, false, trouvee()), (None, false, None));
        assert!(tour(&mut veille, depart + HEURE, true, trouvee()).1);
    }

    #[test]
    fn une_appli_qui_n_a_rien_publie_attend_aussi_le_lendemain() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        assert_eq!(tour(&mut veille, depart, true, Ok(None)), (None, true, None));
        assert!(!tour(&mut veille, depart + HEURE, true, trouvee()).1);
    }

    #[test]
    fn une_horloge_remise_en_arriere_ne_retient_pas_la_recherche() {
        let (mut veille, depart) = (Veille::default(), SystemTime::now());
        assert!(tour(&mut veille, depart, true, trouvee()).1);
        assert!(tour(&mut veille, depart - HEURE * 1000, true, trouvee()).1);
        assert!(!tour(&mut veille, depart - HEURE * 999, true, trouvee()).1);
    }
}

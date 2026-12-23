//! Réglages de Windows à rendre (fonction `reglages-windows`) : ce que l'appli change dans Windows et promet de
//! remettre comme avant (DNS d'une carte, plan d'alimentation, stratégie). L'appli dit comment lire et poser le
//! réglage ([`ReglageWindows`]) ; ce module garde sa valeur d'origine ([`Origines`]).
//!
//! La valeur d'origine est sur le disque **avant** le changement : un arrêt brutal ne la perd pas. Elle n'est oubliée
//! qu'une fois Windows relu : une écriture acceptée ne prouve pas que la valeur est revenue. La première gardée reste
//! la bonne tant qu'elle n'est pas rendue : ni un second changement, ni une relance ne la remplacent.
//!
//! L'appli ne défait que ce qu'elle a fait : un réglage que l'utilisateur ou un autre programme a changé depuis garde
//! sa valeur.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Erreur;
use crate::donnees::{FICHIER_ORIGINES, chemin_lisible, ecrire_entier, lire_avec_patience};

/// Un réglage de Windows que l'appli change, puis rend.
pub trait ReglageWindows {
    /// Ce que l'appli pose, et rien d'autre : une valeur qui bouge seule à côté passerait pour un changement venu
    /// d'ailleurs. Sa forme écrite se relit d'une version de l'appli à l'autre.
    type Valeur: Serialize + DeserializeOwned + PartialEq;

    /// Son nom : un par réglage, le même à chaque lancement (`dns-<carte>`).
    fn nom(&self) -> String;

    /// Ce que Windows dit maintenant.
    ///
    /// # Errors
    /// Windows ne répond pas, ou le réglage n'est plus là (carte débranchée).
    fn lire(&self) -> Result<Self::Valeur, String>;

    /// Demande cette valeur à Windows, et ne rend la main qu'une fois en place : elle est relue aussitôt.
    ///
    /// # Errors
    /// Windows refuse.
    fn poser(&self, valeur: &Self::Valeur) -> Result<(), String>;
}

/// Ce que [`Origines::rendre`] a fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rendu {
    /// Rien n'était gardé : l'appli n'a pas changé ce réglage, ou l'a déjà rendu.
    Rien,
    /// Windows a retrouvé la valeur d'origine.
    Fait,
    /// L'utilisateur ou un autre programme l'a changé depuis : sa valeur reste, celle d'origine est oubliée.
    ChangeDepuis,
}

/// Une valeur d'origine gardée.
#[derive(Clone, Serialize, Deserialize)]
struct Gardee {
    origine: Value,
    /// Ce que l'appli a posé, une fois relu dans Windows. Absent : changement commencé, jamais confirmé.
    #[serde(
        default,
        deserialize_with = "presente",
        skip_serializing_if = "Option::is_none"
    )]
    posee: Option<Value>,
}

/// `null` est une valeur comme une autre (« ce réglage n'existait pas ») : seul un champ absent vaut `None`.
fn presente<'de, D: Deserializer<'de>>(champ: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(champ).map(Some)
}

type Gardees = BTreeMap<String, Gardee>;

/// Les valeurs d'origine des réglages changés, dans `windows-origine.json`. Le fichier n'existe que tant qu'il reste
/// quelque chose à rendre. Un seul processus de l'appli s'en sert.
#[derive(Debug, Clone)]
pub struct Origines {
    chemin: PathBuf,
}

impl Origines {
    /// Gardées dans ce dossier : celui des données (`dossier.racine()`), ou, pour une appli élevée, un dossier réservé
    /// aux administrateurs. Dans le profil, n'importe quel programme choisirait ce qu'elle remet dans Windows avec ses
    /// droits.
    #[must_use]
    pub fn dans(dossier: &Path) -> Self {
        Self {
            chemin: dossier.join(FICHIER_ORIGINES),
        }
    }

    /// Change un réglage, sa valeur d'origine gardée d'abord. S'il a déjà la valeur voulue sans que l'appli l'ait
    /// changé, il n'y aura rien à rendre.
    ///
    /// # Errors
    /// Windows refuse la valeur ou ne la garde pas : celle d'origine est remise. Si elle ne revient pas non plus, le
    /// message le dit et elle reste gardée. Rien n'est changé quand la valeur d'origine ne peut pas être gardée.
    pub fn changer<R: ReglageWindows>(&self, reglage: &R, voulue: &R::Valeur) -> Result<(), String> {
        let _tour = un_a_la_fois();
        let nom = reglage.nom();
        let mut gardees = self.charger()?;
        let actuelle = reglage.lire()?;
        let en_place = actuelle == *voulue;
        let origine = match gardees.get(&nom) {
            Some(gardee) => comprendre(&nom, &gardee.origine)?,
            None if en_place => return Ok(()),
            None => actuelle,
        };
        let mut gardee = Gardee {
            origine: gardable(&origine)?,
            posee: None,
        };
        let posee = gardable(voulue)?;
        if !en_place {
            gardees.insert(nom.clone(), gardee.clone());
            self.enregistrer(&gardees)?;
            if let Err(e) = poser_et_relire(reglage, voulue) {
                poser_et_relire(reglage, &origine).map_err(|suite| {
                    format!(
                        "{e} ; la valeur d'origine n'est pas revenue non plus, elle reste gardée : {suite}"
                    )
                })?;
                gardees.remove(&nom);
                self.enregistrer(&gardees)?;
                return Err(format!("{e} ; la valeur d'origine est remise"));
            }
        }
        gardee.posee = Some(posee);
        gardees.insert(nom, gardee);
        // L'origine est déjà sur le disque : sans cette confirmation, elle sera rendue quoi que dise Windows.
        let _ = self.enregistrer(&gardees);
        Ok(())
    }

    /// Rend à un réglage sa valeur d'origine, puis l'oublie.
    ///
    /// # Errors
    /// Windows ne répond pas, refuse, ou n'a pas repris la valeur : elle reste gardée, pour un nouvel essai.
    pub fn rendre<R: ReglageWindows>(&self, reglage: &R) -> Result<Rendu, String> {
        let _tour = un_a_la_fois();
        let nom = reglage.nom();
        let mut gardees = self.charger()?;
        let Some(gardee) = gardees.get(&nom) else {
            return Ok(Rendu::Rien);
        };
        let origine: R::Valeur = comprendre(&nom, &gardee.origine)?;
        let posee: Option<R::Valeur> = gardee
            .posee
            .as_ref()
            .map(|posee| comprendre(&nom, posee))
            .transpose()?;
        let actuelle = reglage.lire()?;
        let rendu = if actuelle != origine && posee.is_some_and(|posee| posee != actuelle) {
            Rendu::ChangeDepuis
        } else {
            if actuelle != origine {
                poser_et_relire(reglage, &origine)
                    .map_err(|e| format!("la valeur d'origine n'est pas revenue, elle reste gardée : {e}"))?;
            }
            Rendu::Fait
        };
        gardees.remove(&nom);
        self.enregistrer(&gardees)?;
        Ok(rendu)
    }

    /// Les noms des réglages changés et pas encore rendus. À lire au lancement : un arrêt brutal les laisse là.
    ///
    /// # Errors
    /// Le fichier est là, mais ne se lit pas.
    pub fn a_rendre(&self) -> Result<Vec<String>, String> {
        Ok(self.charger()?.into_keys().collect())
    }

    /// Un fichier abîmé ne vaut pas « rien à rendre » : l'appli prendrait alors ce qu'elle a posé pour l'origine.
    fn charger(&self) -> Result<Gardees, String> {
        let octets = lire_avec_patience(&self.chemin, std::thread::sleep)
            .map_err(|e| Erreur::fichier("lecture de", &self.chemin, e).to_string())?;
        let Some(octets) = octets else {
            return Ok(Gardees::new());
        };
        serde_json::from_slice(&octets).map_err(|e| {
            format!(
                "les valeurs d'origine gardées dans {} ne se lisent plus ({e}) : remets ces réglages de Windows à la \
                 main, puis supprime ce fichier",
                chemin_lisible(&self.chemin)
            )
        })
    }

    fn enregistrer(&self, gardees: &Gardees) -> Result<(), String> {
        if gardees.is_empty() {
            return match fs::remove_file(&self.chemin) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    Err(Erreur::fichier("suppression de", &self.chemin, e).to_string())
                }
                _ => Ok(()),
            };
        }
        let texte = serde_json::to_vec_pretty(gardees).map_err(|e| e.to_string())?;
        ecrire_entier(&self.chemin, &texte).map_err(|e| e.to_string())
    }
}

/// Lire, changer Windows puis réécrire le fichier se fait d'un bloc : deux fils se perdraient une origine.
fn un_a_la_fois() -> MutexGuard<'static, ()> {
    static TOUR: Mutex<()> = Mutex::new(());
    TOUR.lock().unwrap_or_else(PoisonError::into_inner)
}

fn poser_et_relire<R: ReglageWindows>(reglage: &R, valeur: &R::Valeur) -> Result<(), String> {
    reglage.poser(valeur)?;
    if reglage.lire()? == *valeur {
        Ok(())
    } else {
        Err("Windows a accepté la valeur, mais ne l'a pas gardée".to_owned())
    }
}

/// La valeur telle qu'elle s'écrit, après avoir vérifié qu'elle se relit à l'identique. Un nombre à virgule arrondi ou
/// un champ oublié à l'écriture se verraient seulement au moment de rendre.
fn gardable<T: Serialize + DeserializeOwned + PartialEq>(valeur: &T) -> Result<Value, String> {
    let refus = |e: String| format!("cette valeur ne peut pas être gardée : {e}");
    let texte = serde_json::to_string(valeur).map_err(|e| refus(e.to_string()))?;
    let relue: T = serde_json::from_str(&texte).map_err(|e| refus(e.to_string()))?;
    if relue != *valeur {
        return Err(refus("elle ne se relit pas à l'identique".to_owned()));
    }
    serde_json::from_str(&texte).map_err(|e| refus(e.to_string()))
}

fn comprendre<T: DeserializeOwned>(nom: &str, gardee: &Value) -> Result<T, String> {
    T::deserialize(gardee).map_err(|e| format!("la valeur gardée pour « {nom} » n'est pas comprise : {e}"))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// Un réglage d'un Windows imité, qui peut ne pas exister (`None`).
    struct Faux<'a> {
        dossier: &'a Path,
        valeur: RefCell<Option<String>>,
        /// Refuse l'écriture, après en avoir fait la moitié.
        refuse: Cell<bool>,
        /// Accepte l'écriture sans rien changer.
        sourd: Cell<bool>,
        /// Ce que le disque gardait au moment de chaque écriture.
        gardees_a_l_ecriture: RefCell<Vec<String>>,
    }

    impl ReglageWindows for Faux<'_> {
        type Valeur = Option<String>;

        fn nom(&self) -> String {
            "essai".to_owned()
        }

        fn lire(&self) -> Result<Self::Valeur, String> {
            Ok(self.valeur.borrow().clone())
        }

        fn poser(&self, valeur: &Self::Valeur) -> Result<(), String> {
            let disque = fs::read_to_string(self.dossier.join(FICHIER_ORIGINES)).unwrap_or_default();
            self.gardees_a_l_ecriture.borrow_mut().push(disque);
            if self.refuse.get() {
                *self.valeur.borrow_mut() = Some("moitié".to_owned());
                return Err("refus de Windows".to_owned());
            }
            if !self.sourd.get() {
                self.valeur.borrow_mut().clone_from(valeur);
            }
            Ok(())
        }
    }

    fn faux<'a>(dossier: &'a Path, valeur: Option<&str>) -> Faux<'a> {
        Faux {
            dossier,
            valeur: RefCell::new(valeur.map(str::to_owned)),
            refuse: Cell::new(false),
            sourd: Cell::new(false),
            gardees_a_l_ecriture: RefCell::default(),
        }
    }

    fn texte(valeur: &str) -> Option<String> {
        Some(valeur.to_owned())
    }

    #[test]
    fn la_valeur_d_origine_est_sur_le_disque_avant_le_changement_puis_revient() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("avant"));
        let origines = Origines::dans(temp.path());
        origines.changer(&windows, &texte("appli")).unwrap();
        assert_eq!(windows.lire().unwrap(), texte("appli"));
        assert!(windows.gardees_a_l_ecriture.borrow()[0].contains("avant"));
        assert_eq!(origines.a_rendre().unwrap(), ["essai"]);

        assert_eq!(origines.rendre(&windows).unwrap(), Rendu::Fait);
        assert_eq!(windows.lire().unwrap(), texte("avant"));
        assert!(!temp.path().join(FICHIER_ORIGINES).exists());
        assert_eq!(origines.rendre(&windows).unwrap(), Rendu::Rien);
    }

    #[test]
    fn la_premiere_origine_reste_apres_un_second_changement_et_une_relance() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("avant"));
        Origines::dans(temp.path())
            .changer(&windows, &texte("un"))
            .unwrap();
        let relance = Origines::dans(temp.path());
        relance.changer(&windows, &texte("deux")).unwrap();
        relance.changer(&windows, &texte("deux")).unwrap();
        assert_eq!(relance.rendre(&windows).unwrap(), Rendu::Fait);
        assert_eq!(windows.lire().unwrap(), texte("avant"));
    }

    #[test]
    fn un_reglage_absent_avant_redevient_absent_et_l_inverse() {
        let temp = tempfile::tempdir().unwrap();
        let origines = Origines::dans(temp.path());
        let absent = faux(temp.path(), None);
        origines.changer(&absent, &texte("appli")).unwrap();
        assert_eq!(origines.rendre(&absent).unwrap(), Rendu::Fait);
        assert_eq!(absent.lire().unwrap(), None);

        let present = faux(temp.path(), Some("avant"));
        origines.changer(&present, &None).unwrap();
        // Retiré par l'appli, puis remis par l'utilisateur : « absent » compte comme une valeur posée.
        *present.valeur.borrow_mut() = texte("ailleurs");
        assert_eq!(origines.rendre(&present).unwrap(), Rendu::ChangeDepuis);
        assert_eq!(present.lire().unwrap(), texte("ailleurs"));
        assert!(origines.a_rendre().unwrap().is_empty());
    }

    #[test]
    fn un_reglage_deja_a_la_valeur_voulue_n_a_rien_a_rendre() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("voulue"));
        let origines = Origines::dans(temp.path());
        origines.changer(&windows, &texte("voulue")).unwrap();
        assert!(windows.gardees_a_l_ecriture.borrow().is_empty());
        assert_eq!(origines.rendre(&windows).unwrap(), Rendu::Rien);
    }

    #[test]
    fn une_ecriture_acceptee_sans_effet_garde_l_origine_pour_un_nouvel_essai() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("avant"));
        let origines = Origines::dans(temp.path());
        origines.changer(&windows, &texte("appli")).unwrap();
        windows.sourd.set(true);
        let erreur = origines.rendre(&windows).unwrap_err();
        assert!(erreur.contains("elle reste gardée"), "{erreur}");
        assert_eq!(origines.a_rendre().unwrap(), ["essai"]);

        windows.sourd.set(false);
        assert_eq!(origines.rendre(&windows).unwrap(), Rendu::Fait);
        assert_eq!(windows.lire().unwrap(), texte("avant"));
    }

    #[test]
    fn un_changement_sans_effet_ne_laisse_rien_a_rendre() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("avant"));
        windows.sourd.set(true);
        let origines = Origines::dans(temp.path());
        let erreur = origines.changer(&windows, &texte("appli")).unwrap_err();
        assert!(erreur.contains("la valeur d'origine est remise"), "{erreur}");
        assert_eq!(windows.lire().unwrap(), texte("avant"));
        assert!(origines.a_rendre().unwrap().is_empty());
    }

    #[test]
    fn un_changement_coupe_a_moitie_se_rend_quoi_que_dise_windows() {
        let temp = tempfile::tempdir().unwrap();
        let windows = faux(temp.path(), Some("avant"));
        windows.refuse.set(true);
        let origines = Origines::dans(temp.path());
        let erreur = origines.changer(&windows, &texte("appli")).unwrap_err();
        assert!(erreur.contains("n'est pas revenue non plus"), "{erreur}");
        assert_eq!(windows.lire().unwrap(), texte("moitié"));

        windows.refuse.set(false);
        assert_eq!(origines.rendre(&windows).unwrap(), Rendu::Fait);
        assert_eq!(windows.lire().unwrap(), texte("avant"));
    }

    #[test]
    fn un_fichier_abime_arrete_tout_sans_etre_remplace() {
        let temp = tempfile::tempdir().unwrap();
        let chemin = temp.path().join(FICHIER_ORIGINES);
        fs::write(&chemin, "{ abîmé").unwrap();
        let windows = faux(temp.path(), Some("appli"));
        let origines = Origines::dans(temp.path());
        assert!(origines.a_rendre().unwrap_err().contains("supprime ce fichier"));
        assert!(origines.rendre(&windows).is_err());
        assert!(origines.changer(&windows, &texte("autre")).is_err());
        assert_eq!(windows.lire().unwrap(), texte("appli"));
        assert_eq!(fs::read_to_string(&chemin).unwrap(), "{ abîmé");
    }

    #[test]
    fn une_valeur_qui_ne_se_relit_pas_a_l_identique_est_refusee_avant_le_changement() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct Partielle {
            gardee: u32,
            #[serde(skip)]
            oubliee: u32,
        }
        assert!(
            gardable(&Partielle {
                gardee: 1,
                oubliee: 0
            })
            .is_ok()
        );
        let erreur = gardable(&Partielle {
            gardee: 1,
            oubliee: 2,
        })
        .unwrap_err();
        assert!(erreur.contains("à l'identique"), "{erreur}");
        assert!(gardable(&f64::NAN).is_err());
    }
}

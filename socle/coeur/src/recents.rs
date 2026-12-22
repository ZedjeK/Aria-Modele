//! Les récents d'une appli à documents (module `fichiers`) : les derniers fichiers ouverts
//! (`Appli::fichiers_recents`) et les derniers dossiers (`Appli::dossiers_recents`), le plus récent d'abord. Deux
//! listes à part, chacune avec son nombre maximal, dans `recents.json` du dossier de données.
//!
//! Seul le cœur écrit ces listes, et seulement avec un chemin que l'utilisateur a désigné (`fenetre::fichiers`
//! le vérifie) : l'interface ne peut pas y glisser un fichier qu'il n'a jamais ouvert. Rouvrir un élément d'une liste
//! le rend de nouveau accessible, sans repasser par la fenêtre « Ouvrir ».
//!
//! Elles se lisent avec tolérance : un fichier absent ou illisible donne des listes vides, jamais une erreur. Mais
//! `recents.json` n'est pas réécrit s'il existe et ne se lit pas (tenu par un autre programme) : les deux listes y
//! passeraient. Abîmé, il repart de zéro sans copie : « Vider la liste » ne doit pas en laisser une ailleurs. Les
//! fonctions sans [`Liste`] portent sur les fichiers.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::donnees::{ecrire_entier, lire_registre};
use crate::{Dossier, Erreur, installation};

pub use crate::donnees::FICHIER_RECENTS;

/// Le plus grand nombre de fichiers gardés (le réglage `fichiersRecents` en reste là).
pub const MAXIMUM: u32 = crate::reglages::FICHIERS_RECENTS_MAX;

/// Les deux listes de `recents.json`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Liste {
    #[default]
    Fichiers,
    Dossiers,
}

/// Ce qu'écrit `recents.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Contenu {
    /// Les fichiers, seuls dans le format des socles d'avant les dossiers.
    chemins: Vec<PathBuf>,
    /// Absents du fichier d'une appli qui n'en garde pas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dossiers: Vec<PathBuf>,
}

impl Contenu {
    fn liste(&mut self, liste: Liste) -> &mut Vec<PathBuf> {
        match liste {
            Liste::Fichiers => &mut self.chemins,
            Liste::Dossiers => &mut self.dossiers,
        }
    }
}

/// Deux changements de la liste en même temps n'en perdent aucun : chaque « lire, changer, écrire » prend ce verrou.
static VERROU: Mutex<()> = Mutex::new(());

fn chemin_liste(dossier: &Dossier) -> PathBuf {
    dossier.racine().join(FICHIER_RECENTS)
}

/// Les deux chemins désignent-ils le même fichier ? Sans tenir compte de la casse, comme Windows.
fn meme(a: &Path, b: &Path) -> bool {
    installation::chemin_comparable(a) == installation::chemin_comparable(b)
}

/// La liste avec ce chemin en tête : retiré d'où il était, puis coupée à `nombre`.
#[must_use]
pub fn avec_en_tete(liste: Vec<PathBuf>, chemin: &Path, nombre: u32) -> Vec<PathBuf> {
    let garder = usize::try_from(nombre.clamp(1, MAXIMUM)).unwrap_or(1);
    let mut nouvelle = Vec::with_capacity(garder);
    nouvelle.push(chemin.to_path_buf());
    nouvelle.extend(liste.into_iter().filter(|c| !meme(c, chemin)));
    nouvelle.truncate(garder);
    nouvelle
}

/// Le chemin est-il dans la liste ?
#[must_use]
pub fn contient(liste: &[PathBuf], chemin: &Path) -> bool {
    liste.iter().any(|c| meme(c, chemin))
}

/// Les fichiers, le plus récent d'abord ; vide si `recents.json` manque ou ne se lit pas.
#[must_use]
pub fn lire(dossier: &Dossier) -> Vec<PathBuf> {
    lire_liste(dossier, Liste::Fichiers)
}

/// Une des listes, le plus récent d'abord ; vide si `recents.json` manque ou ne se lit pas.
#[must_use]
pub fn lire_liste(dossier: &Dossier, liste: Liste) -> Vec<PathBuf> {
    std::mem::take(lire_contenu(dossier).unwrap_or_default().liste(liste))
}

fn lire_contenu(dossier: &Dossier) -> io::Result<Contenu> {
    let mut contenu: Contenu = lire_registre(&chemin_liste(dossier), None)?;
    contenu.chemins.retain(|c| c.is_absolute());
    contenu.dossiers.retain(|c| c.is_absolute());
    Ok(contenu)
}

/// Change une des listes sous le verrou ; l'autre reste telle quelle. `changer` dit s'il y a lieu d'écrire.
fn modifier(
    dossier: &Dossier,
    liste: Liste,
    changer: impl FnOnce(&mut Vec<PathBuf>) -> bool,
) -> Result<(), Erreur> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let chemin = chemin_liste(dossier);
    let mut contenu = lire_contenu(dossier).map_err(|e| Erreur::fichier("lecture de", &chemin, e))?;
    if !changer(contenu.liste(liste)) {
        return Ok(());
    }
    let texte = serde_json::to_vec_pretty(&contenu)
        .map_err(|e| Erreur::fichier("mise en forme de", &chemin, io::Error::from(e)))?;
    ecrire_entier(&chemin, &texte)
}

/// Met ce fichier en tête de la liste, qui garde au plus `nombre` fichiers. Le chemin doit être complet.
///
/// # Errors
/// Un chemin incomplet, ou l'écriture de `recents.json`.
pub fn noter(dossier: &Dossier, chemin: &Path, nombre: u32) -> Result<(), Erreur> {
    noter_dans(dossier, Liste::Fichiers, chemin, nombre)
}

/// Met ce chemin en tête d'une des listes, qui en garde au plus `nombre`. Il doit être complet.
///
/// # Errors
/// Un chemin incomplet, ou l'écriture de `recents.json`.
pub fn noter_dans(dossier: &Dossier, liste: Liste, chemin: &Path, nombre: u32) -> Result<(), Erreur> {
    if !chemin.is_absolute() {
        return Err(Erreur::fichier(
            match liste {
                Liste::Fichiers => "fichier récent refusé (chemin complet attendu) :",
                Liste::Dossiers => "dossier récent refusé (chemin complet attendu) :",
            },
            chemin,
            io::Error::from(io::ErrorKind::InvalidInput),
        ));
    }
    modifier(dossier, liste, |chemins| {
        *chemins = avec_en_tete(std::mem::take(chemins), chemin, nombre);
        true
    })
}

/// Coupe la liste à `nombre` fichiers, quand le réglage baisse.
///
/// # Errors
/// L'écriture de `recents.json`.
pub fn couper(dossier: &Dossier, nombre: u32) -> Result<(), Erreur> {
    let garder = usize::try_from(nombre.clamp(1, MAXIMUM)).unwrap_or(1);
    modifier(dossier, Liste::Fichiers, |chemins| {
        let trop = chemins.len() > garder;
        chemins.truncate(garder);
        trop
    })
}

/// Vide la liste des fichiers.
///
/// # Errors
/// L'écriture de `recents.json`.
pub fn vider(dossier: &Dossier) -> Result<(), Erreur> {
    vider_liste(dossier, Liste::Fichiers)
}

/// Vide une des listes ; l'autre reste.
///
/// # Errors
/// L'écriture de `recents.json`.
pub fn vider_liste(dossier: &Dossier, liste: Liste) -> Result<(), Erreur> {
    modifier(dossier, liste, |chemins| {
        chemins.clear();
        true
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn dossier() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        dossier.preparer().unwrap();
        (temp, dossier)
    }

    #[test]
    fn des_fichiers_notes_en_meme_temps_se_gardent_tous() {
        let (_temp, dossier) = dossier();
        let (fils, tours) = (8, 2);
        let depart = std::sync::Barrier::new(fils);
        std::thread::scope(|portee| {
            for fil in 0..fils {
                let (dossier, depart) = (&dossier, &depart);
                portee.spawn(move || {
                    depart.wait();
                    for tour in 0..tours {
                        let chemin = PathBuf::from(format!(r"C:\Docs\{fil}-{tour}.md"));
                        noter(dossier, &chemin, 100).unwrap();
                    }
                });
            }
        });
        assert_eq!(lire(&dossier).len(), fils * tours);
    }

    #[test]
    fn le_dernier_ouvert_passe_en_tete_sans_doublon() {
        let a = PathBuf::from(r"C:\Docs\a.md");
        let b = PathBuf::from(r"C:\Docs\b.md");
        let liste = avec_en_tete(vec![a.clone(), b.clone()], Path::new(r"c:\docs\B.MD"), 20);
        assert_eq!(liste, vec![PathBuf::from(r"c:\docs\B.MD"), a]);
    }

    #[test]
    fn la_liste_se_coupe_au_nombre_regle() {
        let liste: Vec<PathBuf> = (0..30)
            .map(|i| PathBuf::from(format!(r"C:\Docs\{i}.md")))
            .collect();
        assert_eq!(
            avec_en_tete(liste.clone(), Path::new(r"C:\Docs\neuf.md"), 10).len(),
            10
        );
        // Un réglage hors bornes est ramené entre 1 et le maximum.
        assert_eq!(avec_en_tete(liste, Path::new(r"C:\Docs\neuf.md"), 0).len(), 1);
    }

    #[test]
    fn noter_puis_lire_garde_l_ordre_et_vider_efface() {
        let (_temp, dossier) = dossier();
        assert!(lire(&dossier).is_empty());
        let un = std::env::temp_dir().join("un.md");
        let deux = std::env::temp_dir().join("deux.md");
        noter(&dossier, &un, 20).unwrap();
        noter(&dossier, &deux, 20).unwrap();
        assert_eq!(lire(&dossier), vec![deux.clone(), un.clone()]);
        assert!(contient(&lire(&dossier), &un));
        couper(&dossier, 1).unwrap();
        assert_eq!(lire(&dossier), vec![deux]);
        vider(&dossier).unwrap();
        assert!(lire(&dossier).is_empty());
    }

    #[test]
    fn un_chemin_incomplet_est_refuse() {
        let (_temp, dossier) = dossier();
        assert!(noter(&dossier, Path::new("relatif.md"), 20).is_err());
        assert!(noter_dans(&dossier, Liste::Dossiers, Path::new("relatif"), 20).is_err());
        assert!(lire(&dossier).is_empty());
        assert!(lire_liste(&dossier, Liste::Dossiers).is_empty());
    }

    #[test]
    fn les_fichiers_et_les_dossiers_sont_deux_listes_a_part() {
        let (_temp, dossier) = dossier();
        let base = std::env::temp_dir();
        let fichier = base.join("note.md");
        noter(&dossier, &fichier, 20).unwrap();
        for nom in ["un", "deux", "trois"] {
            noter_dans(&dossier, Liste::Dossiers, &base.join(nom), 2).unwrap();
        }
        // Chacune a son nombre : les dossiers s'arrêtent à deux, le fichier ne compte pas avec eux.
        assert_eq!(lire(&dossier), vec![fichier.clone()]);
        assert_eq!(
            lire_liste(&dossier, Liste::Dossiers),
            vec![base.join("trois"), base.join("deux")]
        );
        // Couper ou vider l'une laisse l'autre.
        couper(&dossier, 1).unwrap();
        vider(&dossier).unwrap();
        assert!(lire(&dossier).is_empty());
        assert_eq!(lire_liste(&dossier, Liste::Dossiers).len(), 2);
        noter(&dossier, &fichier, 20).unwrap();
        vider_liste(&dossier, Liste::Dossiers).unwrap();
        assert_eq!(lire(&dossier), vec![fichier]);
        assert!(lire_liste(&dossier, Liste::Dossiers).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn des_listes_tenues_par_un_autre_programme_ne_sont_pas_reecrites() {
        let (_temp, dossier) = dossier();
        let base = std::env::temp_dir();
        noter(&dossier, &base.join("un.md"), 20).unwrap();
        noter_dans(&dossier, Liste::Dossiers, &base.join("projet"), 20).unwrap();
        let tenu = crate::donnees::tenir(&chemin_liste(&dossier)).unwrap();
        let refus = noter(&dossier, &base.join("deux.md"), 20);
        drop(tenu);
        assert!(refus.is_err(), "l'appli sait que rien n'est noté");
        assert_eq!(lire(&dossier), vec![base.join("un.md")]);
        assert_eq!(lire_liste(&dossier, Liste::Dossiers), vec![base.join("projet")]);
    }

    #[test]
    fn sans_dossiers_le_fichier_garde_son_format_d_avant() {
        let (_temp, dossier) = dossier();
        let fichier = std::env::temp_dir().join("note.md");
        noter(&dossier, &fichier, 20).unwrap();
        let ecrit: serde_json::Value =
            serde_json::from_slice(&fs::read(dossier.racine().join(FICHIER_RECENTS)).unwrap()).unwrap();
        assert_eq!(ecrit, serde_json::json!({ "chemins": [fichier] }));
    }

    #[test]
    fn une_liste_illisible_se_lit_vide_et_ignore_les_chemins_incomplets() {
        let (_temp, dossier) = dossier();
        fs::write(dossier.racine().join(FICHIER_RECENTS), "pas du json").unwrap();
        assert!(lire(&dossier).is_empty());
        let complet = std::env::temp_dir().join("note.md");
        let texte = serde_json::json!({ "chemins": ["relatif.md", complet] }).to_string();
        fs::write(dossier.racine().join(FICHIER_RECENTS), texte).unwrap();
        assert_eq!(lire(&dossier), vec![complet]);
    }
}

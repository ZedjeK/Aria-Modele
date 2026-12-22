//! Le partage de la carte graphique (contrat, « Modules en option ») : l'appli qui charge un modèle déclare la mémoire
//! vidéo qu'elle occupe dans le dossier commun, et peut savoir si une autre appli en occupe déjà. Une déclaration
//! disparaît quand l'appli la lâche, ou quand son processus n'existe plus.

use std::io;

use serde::{Deserialize, Serialize};

use crate::commun::Commun;
use crate::donnees::{ecrire_entier, lire_registre};

/// Une appli qui occupe de la mémoire vidéo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Occupation {
    pub appli: String,
    pub processus: u32,
    /// En mégaoctets.
    pub mo: u64,
}

/// Une [`Occupation`] telle que le fichier la garde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entree {
    appli: String,
    processus: u32,
    mo: u64,
    /// La date de création du processus : son numéro se réutilise, et celui d'une appli plantée peut désigner un autre
    /// programme. Absente d'un fichier écrit par un socle plus ancien : le numéro seul fait foi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cree_le: Option<u64>,
}

/// Les déclarations ; aucune si la liste manque ou est abîmée. Tenue par un autre programme, elle n'est pas vide : c'est
/// une erreur.
fn lire(commun: &Commun) -> io::Result<Vec<Entree>> {
    lire_registre(&commun.carte_graphique(), None)
}

/// Lit, change et réécrit la liste sous le même verrou : lue avant, elle perdrait l'entrée qu'une autre appli y ajoute.
fn modifier(commun: &Commun, appli: &str, changer: impl FnOnce(&mut Vec<Entree>)) -> Result<(), String> {
    let _verrou = commun.verrouiller(appli)?;
    let liste = commun.carte_graphique();
    let mut entrees = lire(commun).map_err(|e| format!("lecture de {} : {e}", liste.display()))?;
    changer(&mut entrees);
    let texte = serde_json::to_string_pretty(&entrees).map_err(|e| e.to_string())?;
    ecrire_entier(&liste, texte.as_bytes()).map_err(|e| e.to_string())
}

/// Le processus de cette entrée tourne-t-il encore ? Un autre programme qui a repris son numéro ne compte pas.
fn tourne(entree: &Entree) -> bool {
    systeme::processus_vivant(entree.processus)
        && entree
            .cree_le
            .is_none_or(|date| systeme::cree_le(entree.processus).is_none_or(|lue| lue == date))
}

/// La déclaration de l'appli, retirée quand elle est lâchée.
#[derive(Debug)]
pub struct Declaration {
    commun: Commun,
    appli: String,
    processus: u32,
}

impl Drop for Declaration {
    fn drop(&mut self) {
        // Un échec ne se dit à personne ici : l'entrée restée ne compte plus dès que ce processus s'arrête, et la
        // prochaine déclaration de l'appli la remplace.
        let _ = modifier(&self.commun, &self.appli, |entrees| {
            entrees.retain(|e| !(e.appli == self.appli && e.processus == self.processus));
        });
    }
}

/// Déclare que ce processus de l'appli occupe `mo` mégaoctets de mémoire vidéo. Une déclaration par processus : lâche
/// la précédente avant d'en faire une autre, sinon elle emporte la nouvelle en partant.
///
/// # Errors
/// Le verrou ou l'écriture du dossier commun échouent.
pub fn declarer(commun: &Commun, appli: &str, mo: u64) -> Result<Declaration, String> {
    let processus = std::process::id();
    let entree = Entree {
        appli: appli.to_owned(),
        processus,
        mo,
        cree_le: systeme::cree_le(processus),
    };
    declarer_pour(commun, entree, &tourne)
}

fn declarer_pour(
    commun: &Commun,
    entree: Entree,
    vivante: &impl Fn(&Entree) -> bool,
) -> Result<Declaration, String> {
    let (appli, processus) = (entree.appli.clone(), entree.processus);
    modifier(commun, &appli, |entrees| {
        entrees.retain(|e| vivante(e) && !(e.appli == appli && e.processus == processus));
        entrees.push(entree);
    })?;
    Ok(Declaration {
        commun: commun.clone(),
        appli,
        processus,
    })
}

/// Les autres applis qui occupent la mémoire vidéo en ce moment : à dire à l'utilisateur avant de charger un modèle.
pub fn autres(commun: &Commun, appli: &str) -> Vec<Occupation> {
    lire(commun)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.appli != appli && tourne(e))
        .map(|e| Occupation {
            appli: e.appli,
            processus: e.processus,
            mo: e.mo,
        })
        .collect()
}

#[cfg(windows)]
mod systeme {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, STILL_ACTIVE};
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// Le processus tourne-t-il encore ?
    #[allow(unsafe_code)]
    pub fn processus_vivant(processus: u32) -> bool {
        // SAFETY : le handle ouvert ici ne sert que dans ce bloc, puis il est fermé ; le code de sortie est écrit
        // dans une variable locale valide.
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, processus) else {
                return false;
            };
            let mut code = 0u32;
            let vivant =
                GetExitCodeProcess(handle, &raw mut code).is_ok() && code == STILL_ACTIVE.0.cast_unsigned();
            let _ = CloseHandle(handle);
            vivant
        }
    }

    /// La date de création d'un processus, en centaines de nanosecondes depuis 1601 ; rien si Windows ne la donne pas.
    #[allow(unsafe_code)]
    pub fn cree_le(processus: u32) -> Option<u64> {
        let mut creation = FILETIME::default();
        let (mut fin, mut noyau, mut calcul) = (creation, creation, creation);
        // SAFETY : le handle ouvert ici ne sert que dans ce bloc, puis il est fermé ; Windows écrit les quatre dates
        // dans des variables locales valides.
        let lue = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, processus).ok()?;
            let lue = GetProcessTimes(
                handle,
                &raw mut creation,
                &raw mut fin,
                &raw mut noyau,
                &raw mut calcul,
            );
            let _ = CloseHandle(handle);
            lue
        };
        lue.ok()?;
        Some(u64::from(creation.dwHighDateTime) << 32 | u64::from(creation.dwLowDateTime))
    }
}

#[cfg(not(windows))]
mod systeme {
    /// Hors de Windows (tests) : un processus est vivant si /proc le connaît.
    pub fn processus_vivant(processus: u32) -> bool {
        std::path::Path::new(&format!("/proc/{processus}")).exists()
    }

    /// Hors de Windows (tests) : le numéro seul fait foi.
    pub fn cree_le(_processus: u32) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Barrier;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// Déclare au nom d'un processus inventé, que rien ne fait passer pour arrêté.
    fn declarer_essai(commun: &Commun, appli: &str, processus: u32, mo: u64) -> Declaration {
        let entree = Entree {
            appli: appli.to_owned(),
            processus,
            mo,
            cree_le: None,
        };
        declarer_pour(commun, entree, &|_| true).unwrap()
    }

    fn annoncees(commun: &Commun) -> Vec<String> {
        lire(commun).unwrap().into_iter().map(|e| e.appli).collect()
    }

    #[test]
    fn une_declaration_se_voit_puis_disparait() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let studio = declarer_essai(&commun, "Aria-Studio", 100, 6000);
        let _md = declarer_essai(&commun, "Aria-MD", 200, 2000);
        assert_eq!(annoncees(&commun), ["Aria-Studio", "Aria-MD"]);
        drop(studio);
        assert_eq!(annoncees(&commun), ["Aria-MD"]);
    }

    #[test]
    fn un_processus_arrete_part_a_la_declaration_suivante() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let _vieille = declarer_essai(&commun, "Aria-JDR", 300, 4000);
        let nouvelle = Entree {
            appli: "Aria-MD".to_owned(),
            processus: 400,
            mo: 2000,
            cree_le: None,
        };
        let _md = declarer_pour(&commun, nouvelle, &|e| e.processus != 300).unwrap();
        assert_eq!(annoncees(&commun), ["Aria-MD"]);
    }

    /// Un antivirus tient la liste : elle n'est pas vide, et les autres applis y restent.
    #[cfg(windows)]
    #[test]
    fn une_liste_tenue_par_un_autre_programme_garde_les_autres_applis() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let _studio = declarer_essai(&commun, "Aria-Studio", 11, 9000);
        let avant = fs::read(commun.carte_graphique()).unwrap();
        let tenue = crate::donnees::tenir(&commun.carte_graphique()).unwrap();
        assert!(declarer(&commun, "Aria-Atrium", 4000).is_err());
        drop(tenue);
        assert_eq!(fs::read(commun.carte_graphique()).unwrap(), avant);
    }

    #[test]
    fn des_declarations_en_meme_temps_se_gardent_toutes() {
        const APPLIS: u32 = 8;
        let temp = tempfile::tempdir().unwrap();
        let commun = &Commun::a(temp.path()).attendre_au_plus(Duration::from_secs(20));
        let depart = &Barrier::new(APPLIS as usize);
        let declarations: Vec<Declaration> = thread::scope(|s| {
            let fils: Vec<_> = (0..APPLIS)
                .map(|n| {
                    s.spawn(move || {
                        depart.wait();
                        declarer_essai(commun, &format!("Aria-{n}"), 1000 + n, 100)
                    })
                })
                .collect();
            fils.into_iter().map(|f| f.join().unwrap()).collect()
        });
        let mut vues: Vec<u32> = lire(commun).unwrap().iter().map(|e| e.processus).collect();
        vues.sort_unstable();
        assert_eq!(vues, (1000..1000 + APPLIS).collect::<Vec<_>>());
        // Lâchées ensemble, aucune ne reste annoncée.
        thread::scope(|s| {
            for declaration in declarations {
                s.spawn(move || drop(declaration));
            }
        });
        assert_eq!(lire(commun).unwrap(), []);
    }

    #[test]
    fn lacher_pendant_une_ecriture_courte_retire_bien_l_entree() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let declaration = declarer_essai(&commun, "Aria-Studio", 100, 6000);
        let verrou = commun.verrouiller("Aria-MD").unwrap();
        let ecriture = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            drop(verrou);
        });
        drop(declaration);
        ecriture.join().unwrap();
        assert_eq!(lire(&commun).unwrap(), []);
    }

    /// Un numéro de processus se réutilise : celui d'une appli plantée peut désigner aujourd'hui un autre programme.
    #[cfg(windows)]
    #[test]
    fn un_numero_de_processus_repris_par_un_autre_ne_compte_plus() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let moi = std::process::id();
        // Le numéro de ce processus, avec la date de création d'un autre.
        let texte = format!(r#"[{{"appli": "Aria-JDR", "processus": {moi}, "mo": 4000, "creeLe": 1}}]"#);
        fs::write(commun.carte_graphique(), texte).unwrap();
        assert_eq!(autres(&commun, "Aria-MD"), []);
        // Avec la sienne, il compte.
        let _studio = declarer(&commun, "Aria-Studio", 6000).unwrap();
        assert!(
            lire(&commun)
                .unwrap()
                .iter()
                .all(|e| e.cree_le.is_some_and(|date| date > 1))
        );
        assert_eq!(autres(&commun, "Aria-MD").len(), 1);
    }

    #[test]
    fn le_fichier_se_lit_d_un_socle_a_l_autre() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        // Écrit par un socle plus ancien, sans date : le numéro seul fait foi.
        let ancienne = Occupation {
            appli: "Aria-JDR".to_owned(),
            processus: std::process::id(),
            mo: 4000,
        };
        let texte = serde_json::to_string(&[&ancienne]).unwrap();
        fs::write(commun.carte_graphique(), texte).unwrap();
        assert_eq!(autres(&commun, "Aria-MD"), [ancienne]);
        // Et il relit ce que ce socle écrit : la date en plus ne le gêne pas.
        let _studio = declarer(&commun, "Aria-Studio", 6000).unwrap();
        let texte = fs::read_to_string(commun.carte_graphique()).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Occupation>>(&texte).unwrap().len(), 2);
    }
}

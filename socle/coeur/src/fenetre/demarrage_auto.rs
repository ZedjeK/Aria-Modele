//! « Démarrer avec Windows », côté appli : l'état relu dans le registre à chaque fois, et la case des réglages et
//! du menu de l'icône. Seulement pour une appli qui sert en arrière-plan (`identite::en_fond()`).

use crate::{identite, journal};
use tauri::{AppHandle, Emitter, State};

use super::Etat;
use super::icone::MENU;

/// Windows lancera-t-il l'appli à l'ouverture de session ?
pub fn est_actif() -> bool {
    #[cfg(windows)]
    {
        identite::en_fond() && crate::demarrage::windows::est_inscrit()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Au lancement de l'exe installé : l'entrée de l'appli qui lance un autre exe (la copie d'avant l'installation,
/// l'ancienne version d'une refonte) lance désormais celui-ci. Le changement est noté au journal.
pub fn suivre(dossier: &crate::Dossier, exe: &std::path::Path) {
    if !identite::en_fond() {
        return;
    }
    #[cfg(windows)]
    {
        let bilan = match crate::demarrage::windows::suivre(exe) {
            Ok(None) => return,
            Ok(Some(avant)) => {
                format!("l'entrée lançait un autre exe ({avant}) : elle lance maintenant celui-ci")
            }
            Err(e) => format!("l'entrée lance un autre exe et n'a pas pu être reprise : {e}"),
        };
        journal::consigner(dossier, "démarrage auto", &bilan);
    }
    #[cfg(not(windows))]
    {
        let _ = (dossier, exe);
    }
}

fn inscrire(actif: bool) -> Result<(), String> {
    if !identite::en_fond() {
        return Err("cette appli ne démarre pas avec Windows".to_owned());
    }
    #[cfg(windows)]
    {
        use crate::demarrage::windows;
        let resultat = if actif {
            std::env::current_exe().and_then(|exe| windows::inscrire(&exe))
        } else {
            windows::desinscrire()
        };
        resultat.map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = actif;
        Err("Windows seulement".to_owned())
    }
}

#[tauri::command]
pub fn lire_demarrage_auto() -> bool {
    est_actif()
}

/// Coche ou décoche « Démarrer avec Windows », et renvoie l'état relu ensuite.
#[tauri::command]
pub fn regler_demarrage_auto(app: AppHandle, etat: State<'_, Etat>, actif: bool) -> Result<bool, String> {
    inscrire(actif).map_err(|e| format!("le démarrage avec Windows n'a pas pu être changé : {e}"))?;
    let bilan = if actif {
        "démarrage avec Windows activé"
    } else {
        "démarrage avec Windows désactivé"
    };
    journal::consigner(&etat.dossier, "démarrage auto", bilan);
    // L'alerte « ne démarrera pas avec Windows » suit la case, pour une appli qui attend de démarrer avec lui.
    super::icone::relire_demarrage(&app);
    let _ = app.emit_to(MENU, "etat-icone", ());
    Ok(est_actif())
}

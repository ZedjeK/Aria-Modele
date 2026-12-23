//! « Désinstaller », dans les Paramètres (vue `Parametres.svelte`) : retire le démarrage automatique, le raccourci
//! du Bureau s'il pointe vers l'appli, puis `programme\` : tout de suite si l'exe en cours n'en vient pas, sinon par
//! une copie de l'exe, une fois l'appli fermée (par « Fermer l'appli », ou de toute autre façon : voir
//! [`a_la_sortie`]). Les données restent, et la copie de l'exe ne laisse pas la sienne dans leur cache. Si
//! l'utilisateur coche « Supprimer aussi mes données », elle efface tout le dossier de données, sauf ce que l'appli
//! garde. Le dossier commun `.Aria` n'est jamais touché.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::desinstallation::{self, Programme};
use crate::installation::nom_exe;
use crate::{Dossier, journal};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::Etat;
use super::commandes::AGarder;
use super::icone::MENU;
use super::raccourci;

/// Le genre des lignes du journal.
const GENRE: &str = "désinstallation";

/// Ce que la copie de fin attend au plus la fermeture de l'appli.
const ATTENTE_FERMETURE: Duration = Duration::from_secs(60);

/// Ce que la copie de fin reprend au plus la suppression d'un fichier encore verrouillé.
const REPRISE: Duration = Duration::from_secs(5);

const PORTABLE: &str = "aucune appli installée (mode portable)";
const A_LA_FERMETURE: &str = "sera supprimé une fois l'appli fermée";
const CONFIE: &str = "Programme : confié à une copie de l'exe, supprimé une fois l'appli fermée";
const HORS_DU_CACHE: &str = "Programme : rien supprimé, la copie de fin ne tourne pas depuis le cache";
const PAS_FERMEE: &str = "Programme : rien supprimé, l'appli ne s'est pas fermée à temps";
const EFFACEES_A_LA_FERMETURE: &str = "seront effacées une fois l'appli fermée";
const CHEMIN_ILLISIBLE: &str = "chemin que cmd ne peut pas lire";
const OUVERTE_AVEC_LES_DROITS: &str = "l'appli est ouverte avec les droits administrateur. Ferme-la, puis rouvre-la d'un \
                                       simple double-clic.";

/// Une étape de la désinstallation, telle que l'interface la montre.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etape {
    etape: &'static str,
    reussie: bool,
    bilan: String,
}

/// Ce que la désinstallation a fait.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanDesinstallation {
    etapes: Vec<Etape>,
    /// Le dossier de données.
    donnees: String,
    /// `programme\` ou les données seront supprimés une fois l'appli fermée : l'interface propose de la fermer.
    a_la_fermeture: bool,
    /// Le dossier de données sera effacé une fois l'appli fermée.
    donnees_effacees: bool,
    /// Ce que l'appli y garde, ou pourquoi elle ne sait pas le dire : le bilan ne conseille jamais de le supprimer.
    a_garder: AGarder,
}

/// Ce que l'appli retire de ce qu'elle a posé hors de son dossier : le nom de l'étape et ce qui retire
/// (`Appli::a_la_desinstallation`).
pub(super) type Retrait<C> = (
    &'static str,
    Box<dyn Fn(&C) -> Result<String, String> + Send + Sync>,
);

/// Les retraits déclarés par l'appli, dans l'ordre de déclaration.
pub struct Retraits(pub(super) Vec<Retrait<AppHandle>>);

/// Les étapes du socle : un retrait de l'appli ne peut pas prendre leur nom, le dialogue les distingue par lui.
const ETAPES_DU_SOCLE: [&str; 6] = [
    "Démarrage avec Windows",
    "Raccourci du Bureau",
    "Associations de fichiers",
    "Notifications",
    "Programme",
    "Données",
];

/// Au lancement : chaque retrait déclaré a un nom à lui.
pub(super) fn verifier_retraits<C>(retraits: &[Retrait<C>]) -> Result<(), String> {
    for (rang, (etape, _)) in retraits.iter().enumerate() {
        let deja_pris =
            ETAPES_DU_SOCLE.contains(etape) || retraits.iter().take(rang).any(|(autre, _)| autre == etape);
        if etape.trim().is_empty() || deja_pris {
            return Err(format!(
                "a_la_desinstallation : « {etape} » ne peut pas nommer une étape (vide ou déjà prise)."
            ));
        }
    }
    Ok(())
}

/// Les étapes faites, notées au journal au fur et à mesure.
struct Suivi<'a> {
    dossier: &'a Dossier,
    etapes: Vec<Etape>,
}

impl Suivi<'_> {
    fn noter(&mut self, etape: &'static str, issue: Result<String, String>) {
        let (reussie, bilan) = match issue {
            Ok(bilan) => (true, bilan),
            Err(bilan) => (false, bilan),
        };
        journal::consigner(self.dossier, GENRE, &format!("{etape} : {bilan}"));
        self.etapes.push(Etape {
            etape,
            reussie,
            bilan,
        });
    }
}

/// Joue chaque retrait de l'appli, une étape par retrait : un échec n'arrête pas les suivants.
fn jouer_retraits<C>(suivi: &mut Suivi<'_>, retraits: &[Retrait<C>], contexte: &C) {
    for (etape, retirer) in retraits {
        let issue = retirer(contexte).map_err(|e| format!("pas retiré : {e}"));
        suivi.noter(etape, issue);
    }
}

/// Le nom des étapes que l'appli ajoute, pour que le dialogue les annonce avant de désinstaller.
#[tauri::command(rename = "socle_retraits")]
pub fn retraits(retraits: State<'_, Retraits>) -> Vec<&'static str> {
    retraits.0.iter().map(|(etape, _)| *etape).collect()
}

/// Désinstalle : démarrage automatique, raccourci du Bureau, ce que l'appli a déclaré retirer, puis `programme\` (tout
/// de suite, ou une fois l'appli fermée). Chaque étape est tentée même si une autre échoue ; le bilan dit laquelle. Les données restent, sauf avec
/// `effacer_donnees` (case cochée par l'utilisateur) : elles sont alors effacées une fois l'appli fermée.
// Sur un fil à part : la copie ne fige pas la fenêtre.
#[tauri::command(async, rename = "socle_desinstaller")]
pub fn desinstaller(
    app: AppHandle,
    etat: State<'_, Etat>,
    effacer_donnees: bool,
) -> Result<BilanDesinstallation, String> {
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = etat.dossier.programme();
    let mut suivi = Suivi {
        dossier: &etat.dossier,
        etapes: Vec::new(),
    };

    let demarrage = oublier_demarrage(&etat.dossier)
        .map(|retire| if retire { "retiré" } else { "aucune entrée" }.to_owned())
        .map_err(|e| format!("pas retiré : {e}"));
    suivi.noter("Démarrage avec Windows", demarrage);
    // Le menu de l'icône relit sa case « Démarrer avec Windows » ; sans icône, personne n'écoute.
    let _ = app.emit_to(MENU, "etat-icone", ());

    let installe = programme.join(nom_exe());
    let raccourci = retirer_raccourci(&app, &[installe.as_path(), exe.as_path()]);
    suivi.noter("Raccourci du Bureau", raccourci);

    #[cfg(feature = "fichiers")]
    suivi.noter(
        "Associations de fichiers",
        super::fichiers::retirer_associations(),
    );
    #[cfg(feature = "notifications")]
    suivi.noter("Notifications", super::notifications::retirer_inscription());

    // Tant que le programme est là : un retrait peut s'en servir.
    jouer_retraits(&mut suivi, &app.state::<Retraits>().0, &app);

    let sort = sort_du_programme(&etat.dossier, &exe);
    let issue = match sort {
        Programme::Absent => Ok(PORTABLE.to_owned()),
        Programme::Maintenant => desinstallation::vider_programme(&programme).resume(&programme),
        Programme::ALaFermeture => Ok(A_LA_FERMETURE.to_owned()),
    };
    suivi.noter("Programme", issue);
    // Quelle que soit la façon dont l'appli se fermera, programme\ sera confié à la copie de fin.
    if sort == Programme::ALaFermeture {
        etat.desinstallee.store(true, Ordering::SeqCst);
    }

    // Lu une fois : l'étape « Données » et le bilan disent la même chose.
    let gardes = desinstallation::gardes_en_place(&etat.dossier, etat.garder_a_l_effacement);
    let effacables = sans_les_droits(&etat.dossier).and_then(|()| gardes.clone());
    let donnees = choisir_les_donnees(&etat.effacer_donnees, &etat.dossier, effacer_donnees, &effacables);
    let donnees_effacees = matches!(donnees, Some(Ok(_)));
    if let Some(issue) = donnees {
        suivi.noter("Données", issue);
    }

    Ok(BilanDesinstallation {
        etapes: suivi.etapes,
        donnees: etat.dossier.racine().display().to_string(),
        a_la_fermeture: sort == Programme::ALaFermeture || donnees_effacees,
        donnees_effacees,
        a_garder: AGarder::de(gardes),
    })
}

/// Une appli élevée efface les données sans les droits administrateur : leur dossier est à l'utilisateur. Un double-clic
/// l'ouvre ainsi ; sans contrôle de compte, elle les a toujours, et rien n'est refusé.
///
/// # Errors
/// Elle est ouverte « en tant qu'administrateur » : la raison, et quoi faire.
pub(super) fn sans_les_droits(dossier: &Dossier) -> Result<(), String> {
    permis(
        dossier.reserve().is_some(),
        super::installation::droits_empruntes(),
    )
}

fn permis(elevee: bool, droits_empruntes: bool) -> Result<(), String> {
    if elevee && droits_empruntes {
        return Err(OUVERTE_AVEC_LES_DROITS.to_owned());
    }
    Ok(())
}

/// L'étape « Données » : `a_la_fermeture` dit si elles seront effacées une fois l'appli fermée. Le dernier choix seul
/// compte : une désinstallation sans la case annule un effacement demandé plus tôt. `gardes` : ce que l'appli garde, ou
/// pourquoi rien ne doit être effacé. Rend le bilan de l'étape ; rien sans la case.
fn choisir_les_donnees(
    a_la_fermeture: &AtomicBool,
    dossier: &Dossier,
    effacer: bool,
    gardes: &Result<Vec<(String, String)>, String>,
) -> Option<Result<String, String>> {
    a_la_fermeture.store(false, Ordering::SeqCst);
    if !effacer {
        return None;
    }
    let racine = dossier.racine();
    if !effacable(racine) {
        return Some(Err(format!(
            "gardées : {} n'est pas un dossier de données d'appli Aria",
            racine.display()
        )));
    }
    Some(match gardes {
        Err(raison) => Err(format!("gardées : {raison}")),
        Ok(gardes) => {
            a_la_fermeture.store(true, Ordering::SeqCst);
            Ok(effacees_sauf(gardes))
        }
    })
}

/// Le bilan d'un effacement à venir, avec le nom de ce qui restera.
fn effacees_sauf(gardes: &[(String, String)]) -> String {
    if gardes.is_empty() {
        return EFFACEES_A_LA_FERMETURE.to_owned();
    }
    format!("{EFFACEES_A_LA_FERMETURE}, sauf {}", noms_de(gardes).join(", "))
}

/// Le nom seul des dossiers gardés.
fn noms_de(gardes: &[(String, String)]) -> Vec<&str> {
    gardes.iter().map(|(nom, _)| nom.as_str()).collect()
}

/// Le dossier de l'utilisateur, parent du dossier de données.
fn profil() -> Option<std::path::PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
}

/// Le dossier de données est-il bien `<profil>\.Aria-<Nom>` de cette appli ? Sinon, rien ne s'efface.
fn effacable(racine: &Path) -> bool {
    racine.file_name().and_then(|n| n.to_str()) == Some(crate::identite::dossier_donnees())
        && profil().is_some_and(|p| desinstallation::racine_effacable(racine, &p))
}

/// Retire le raccourci du Bureau s'il pointe vers l'appli ; un raccourci vers autre chose reste.
fn retirer_raccourci(app: &AppHandle, exes: &[&Path]) -> Result<String, String> {
    let Some(lien) = raccourci::chemin(app) else {
        return Ok("Bureau introuvable, rien à retirer".to_owned());
    };
    if !lien.is_file() {
        return Ok("aucun raccourci".to_owned());
    }
    let cible = raccourci::cible(&lien).map_err(|e| format!("cible illisible, gardé : {e}"))?;
    if !desinstallation::raccourci_a_nous(&cible, exes) {
        return Ok("il pointe vers un autre programme : gardé".to_owned());
    }
    fs::remove_file(&lien).map_err(|e| format!("pas retiré : {e}"))?;
    Ok("retiré".to_owned())
}

/// Ferme l'appli après la désinstallation. Si elle tourne depuis `programme\`, une copie de l'exe, rangée dans le
/// cache, attend sa fermeture puis vide `programme\`.
// Sur un fil à part : pour une appli élevée, Windows demande l'accord, et la fenêtre se figerait en l'attendant.
#[tauri::command(async, rename = "socle_fermer_apres_desinstallation")]
pub fn fermer_apres_desinstallation(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    confier_la_fin(&etat)?;
    app.exit(0);
    Ok(())
}

/// À la fermeture de l'appli : désinstallée sans passer par « Fermer l'appli » (Quitter, croix), `programme\` est
/// confié maintenant à la copie de fin. Un échec est noté au journal : il n'y a plus de fenêtre pour le dire.
pub fn a_la_sortie(etat: &Etat) {
    if let Err(e) = confier_la_fin(etat) {
        journal::consigner(&etat.dossier, GENRE, &format!("Programme : {e}"));
    }
}

/// Confie ce qui reste à supprimer, s'il en reste.
fn confier_la_fin(etat: &Etat) -> Result<(), String> {
    une_seule_fois(&etat.desinstallee, &etat.effacer_donnees, |effacer| {
        confier(&etat.dossier, effacer, etat.garder_a_l_effacement)
    })
}

/// Joue `confier` si une fin est demandée, puis oublie la demande. « Fermer l'appli » le fait sur un autre fil que la
/// fermeture de la fenêtre : la seconde attend la première, et n'a plus rien à confier. Un échec laisse la demande, pour
/// l'essai suivant.
fn une_seule_fois(
    desinstallee: &AtomicBool,
    effacer_donnees: &AtomicBool,
    confier: impl FnOnce(bool) -> Result<(), String>,
) -> Result<(), String> {
    static EN_COURS: Mutex<()> = Mutex::new(());
    let _seul = EN_COURS.lock().unwrap_or_else(PoisonError::into_inner);
    let effacer = effacer_donnees.load(Ordering::SeqCst);
    if !desinstallee.load(Ordering::SeqCst) && !effacer {
        return Ok(());
    }
    confier(effacer)?;
    desinstallee.store(false, Ordering::SeqCst);
    effacer_donnees.store(false, Ordering::SeqCst);
    Ok(())
}

/// Retire le démarrage avec Windows : l'entrée du registre et, pour une appli élevée, sa tâche planifiée. Vrai s'il y
/// avait quelque chose à retirer.
fn oublier_demarrage(dossier: &Dossier) -> std::io::Result<bool> {
    let entree = systeme::oublier_demarrage()?;
    // La tâche élevée ne se retire qu'avec les droits : sans eux, la copie élevée s'en charge à la fermeture.
    #[cfg(all(windows, feature = "droits"))]
    if dossier.reserve().is_some() && super::installation::est_eleve() {
        let tache = crate::demarrage::tache::windows::oublier(crate::demarrage::nom_valeur())?;
        return Ok(tache | entree);
    }
    let _ = dossier;
    Ok(entree)
}

/// Ce qu'il advient du programme. Celui d'une appli élevée part toujours à la fermeture, dossier entier : il porte
/// aussi le dossier de WebView2, ouvert même quand l'appli tourne depuis le zip.
fn sort_du_programme(dossier: &Dossier, exe: &Path) -> Programme {
    match desinstallation::sort_de_programme(exe, &dossier.programme()) {
        Programme::Maintenant if dossier.reserve().is_some() => Programme::ALaFermeture,
        sort => sort,
    }
}

/// Pour une appli élevée : aucune copie de l'exe dans le profil, d'où un programme sans droits pourrait la remplacer
/// avant son lancement. `cmd`, de Windows, retire le dossier réservé une fois l'appli fermée.
fn confier_sans_copie(dossier: &Dossier, effacer: bool, gardes: &[(&str, &str)]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = dossier.programme();
    if sort_du_programme(dossier, &exe) == Programme::ALaFermeture {
        let a_la_main = format!(
            "Supprime {} à la main, une fois l'appli fermée.",
            programme.display()
        );
        let commande = systeme::commande_effacement(&programme).ok_or_else(|| a_la_main.clone())?;
        systeme::effacer_apres(&commande)
            .map_err(|e| format!("Préparation impossible : {e}. {a_la_main}"))?;
        journal::consigner(dossier, GENRE, "Programme : retiré à la fermeture");
    }
    if effacer {
        effacer_donnees(dossier, gardes);
    }
    Ok(())
}

/// Dans la copie élevée : retire la tâche de démarrage et le dossier du programme d'une appli élevée, une fois
/// l'appli fermée. Les données ne sont pas touchées.
#[cfg(feature = "droits")]
pub(super) fn retirer_eleve(_demande: &serde_json::Value) -> Result<serde_json::Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    #[cfg(windows)]
    crate::demarrage::tache::windows::oublier(crate::demarrage::nom_valeur())
        .map_err(|e| format!("la tâche de démarrage n'a pas pu être retirée : {e}"))?;
    confier_sans_copie(&dossier, false, &[])?;
    Ok(serde_json::Value::Null)
}

/// Lance la copie de l'exe qui videra `programme\` (si l'appli tourne depuis là) et, avec `effacer`, tout le dossier
/// de données, une fois l'appli fermée. Une appli élevée s'en passe, quelle que soit la façon dont elle se ferme
/// ([`confier_sans_copie`]).
fn confier(dossier: &Dossier, effacer: bool, gardes: &[(&str, &str)]) -> Result<(), String> {
    if dossier.reserve().is_some() {
        #[cfg(feature = "droits")]
        if !super::installation::est_eleve() {
            // Le programme part par une copie élevée ; les données, elles, s'effacent ensuite sans les droits.
            super::droits::lancer_la_copie(dossier, super::droits::RETIRER, &serde_json::Value::Null)?;
            if !effacer {
                return Ok(());
            }
        } else {
            return confier_sans_copie(dossier, effacer, gardes);
        }
        #[cfg(not(feature = "droits"))]
        return confier_sans_copie(dossier, effacer, gardes);
    }
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let programme = dossier.programme();
    if desinstallation::sort_de_programme(&exe, &programme) != Programme::ALaFermeture && !effacer {
        return Ok(());
    }
    let echec = |e: std::io::Error| {
        let a_la_main = desinstallation::a_la_main(dossier, effacer, gardes);
        format!("Préparation impossible : {e}. {a_la_main}")
    };
    let aide = desinstallation::preparer_aide(&exe, &dossier.cache()).map_err(echec)?;
    // La copie tourne seule : l'appli ne l'attend pas, elle se ferme juste après.
    let mut copie = Command::new(&aide);
    copie
        .arg(desinstallation::ARGUMENT_FINIR)
        .arg(std::process::id().to_string())
        .current_dir(dossier.racine());
    if effacer {
        copie.arg(desinstallation::ARGUMENT_EFFACER);
    }
    let _copie = copie.spawn().map_err(echec)?;
    journal::consigner(dossier, GENRE, CONFIE);
    Ok(())
}

/// La copie de l'exe, lancée avec `--finir-desinstallation <numéro>` : attend la fin de l'appli, vide
/// `programme\` et note le bilan au journal. Avec `effacer`, efface ensuite tout le dossier de données, elle comprise
/// (par `cmd`, une fois arrêtée) ; sinon, seul son propre dossier part, de la même façon. Seulement depuis
/// `cache\desinstallation\` ; ailleurs, rien.
pub fn finir(dossier: &Dossier, processus: u32, effacer: bool, gardes: &[(&str, &str)]) {
    let cache = dossier.cache();
    let copie = std::env::current_exe()
        .ok()
        .filter(|exe| desinstallation::est_l_aide(exe, &cache));
    let Some(copie) = copie else {
        journal::consigner(dossier, GENRE, HORS_DU_CACHE);
        return;
    };
    if !systeme::attendre_fin(processus, ATTENTE_FERMETURE) {
        journal::consigner(dossier, GENRE, PAS_FERMEE);
        return;
    }
    // Le programme d'une appli élevée ne se vide qu'avec les droits : sans eux, une copie élevée s'en charge.
    if dossier.reserve().is_none() || droits_admin() {
        let programme = dossier.programme();
        let bilan = desinstallation::vider_programme_en_attendant(&programme, REPRISE);
        let texte = match bilan.resume(&programme) {
            Ok(texte) | Err(texte) => texte,
        };
        journal::consigner(dossier, GENRE, &format!("Programme : {texte}"));
    }
    if effacer {
        effacer_donnees(dossier, gardes);
    } else {
        retirer_la_copie(dossier, &copie, super::installation::est_eleve());
    }
}

/// Les données restent, et aucun lancement ne viendra plus nettoyer leur cache : la copie de fin y fait supprimer son
/// dossier, et rien d'autre, une fois arrêtée. Quand elle ne le peut pas, elle reste, et le journal dit où.
fn retirer_la_copie(dossier: &Dossier, copie: &Path, eleve: bool) {
    let cache = dossier.cache();
    let issue = desinstallation::copie_a_retirer(copie, &cache, eleve)
        .map_err(str::to_owned)
        .and_then(|cible| systeme::commande_effacement(&cible).ok_or_else(|| CHEMIN_ILLISIBLE.to_owned()))
        .and_then(|commande| {
            systeme::effacer_apres(&commande).map_err(|e| format!("cmd n'a pas pu être lancé : {e}"))
        });
    let bilan = match issue {
        Ok(()) => "retirée du cache dans quelques secondes".to_owned(),
        Err(raison) => format!(
            "laissée dans {} ({raison}) : supprime ce dossier à la main",
            desinstallation::dossier_aide(&cache).display()
        ),
    };
    journal::consigner(dossier, GENRE, &format!("Copie de l'exe : {bilan}"));
}

/// Attend la fin d'un processus, au plus `delai` (voir `systeme::attendre_fin`).
pub(super) fn attendre_fin(processus: u32, delai: Duration) -> bool {
    systeme::attendre_fin(processus, delai)
}

/// L'appli tourne-t-elle avec les droits administrateur ?
fn droits_admin() -> bool {
    #[cfg(feature = "droits")]
    return super::installation::est_eleve();
    #[cfg(not(feature = "droits"))]
    false
}

/// Efface le dossier de données : tout de suite, sauf la copie de fin, qui tourne, et les dossiers que l'appli garde
/// (`Appli::garder_a_l_effacement` et `Appli::garder_selon`, relus à cet instant) ; puis, par `cmd`, une fois la copie
/// arrêtée, le dossier entier, ou seulement `cache\` s'il y a des dossiers gardés. Rien n'est effacé si le dossier
/// n'est pas celui d'une appli Aria.
fn effacer_donnees(dossier: &Dossier, gardes: &[(&str, &str)]) {
    let racine = dossier.racine();
    let Some(_profil) = profil().filter(|_| effacable(racine)) else {
        journal::consigner(
            dossier,
            GENRE,
            "Données : gardées, le dossier n'est pas celui d'une appli Aria",
        );
        return;
    };
    let gardes =
        match sans_les_droits(dossier).and_then(|()| desinstallation::gardes_en_place(dossier, gardes)) {
            Ok(gardes) => gardes,
            Err(raison) => {
                journal::consigner(dossier, GENRE, &format!("Données : gardées, {raison}"));
                return;
            }
        };
    let gardes = noms_de(&gardes);
    let restes = desinstallation::effacer_donnees_sauf_aide(racine, &gardes);
    // Avec des dossiers gardés, le dossier de données reste : cmd n'emporte que cache\, où tourne la copie de fin.
    let cible = if gardes.is_empty() {
        racine.to_path_buf()
    } else {
        dossier.cache()
    };
    let Some(commande) = systeme::commande_effacement(&cible) else {
        // Le journal a déjà été effacé : il est recréé pour dire ce qui reste.
        journal::consigner(
            dossier,
            GENRE,
            &format!(
                "Données : effacées, sauf la copie de fin ({CHEMIN_ILLISIBLE}) : supprime {} à la main",
                cible.display()
            ),
        );
        return;
    };
    // Cette ligne part avec le dossier si cmd l'efface ; elle ne reste que si l'effacement a échoué.
    let mut note = if gardes.is_empty() {
        format!(
            "Données : pas entièrement effacées, supprime {} à la main",
            racine.display()
        )
    } else {
        format!(
            "Données : effacées, sauf {} (gardés par l'appli), dans {}",
            gardes.join(", "),
            racine.display()
        )
    };
    if !restes.is_empty() {
        note.push_str(&format!(
            " (encore utilisés au premier essai : {})",
            restes.join(" ; ")
        ));
    }
    if let Err(e) = systeme::effacer_apres(&commande) {
        note.push_str(&format!(" (cmd n'a pas pu être lancé : {e})"));
    }
    journal::consigner(dossier, GENRE, &note);
}

/// Ce que la désinstallation demande à Windows.
#[cfg(windows)]
mod systeme {
    use std::io;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

    use crate::demarrage::windows::systeme32;

    /// Retire le démarrage automatique : `Run` et `StartupApproved`. Vrai s'il y avait une entrée à retirer.
    pub fn oublier_demarrage() -> io::Result<bool> {
        crate::demarrage::windows::oublier_et_dire()
    }

    /// La ligne que `cmd` exécutera pour effacer `chemin` ; rien si elle ne peut pas l'écrire sans risque.
    pub fn commande_effacement(chemin: &std::path::Path) -> Option<String> {
        crate::desinstallation::commande_effacement(chemin, &systeme32().join("ping.exe"))
    }

    /// Lance `cmd` avec cette ligne, sans fenêtre, depuis `System32`, sans l'attendre : ni lui ni `ping` ne se
    /// cherchent dans un dossier de l'utilisateur.
    pub fn effacer_apres(ligne: &str) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        /// Pas de console pour cmd.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let systeme = systeme32();
        std::process::Command::new(systeme.join("cmd.exe"))
            .raw_arg(ligne)
            .current_dir(&systeme)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }

    /// Attend la fin du processus, au plus `delai`. Vrai s'il s'est terminé, ou si son numéro n'existe plus (déjà
    /// terminé) ; faux s'il tourne encore ou ne s'ouvre pas pour une autre raison (accès refusé).
    #[allow(unsafe_code)]
    pub fn attendre_fin(processus: u32, delai: Duration) -> bool {
        let millisecondes = u32::try_from(delai.as_millis()).unwrap_or(u32::MAX);
        // SAFETY : le handle ouvert ici ne sert que dans ce bloc, puis il est fermé ; aucun tampon n'est passé.
        unsafe {
            let handle = match OpenProcess(PROCESS_SYNCHRONIZE, false, processus) {
                Ok(handle) => handle,
                Err(e) => return e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
            };
            let attente = WaitForSingleObject(handle, millisecondes);
            // Un handle qui ne se ferme pas sera rendu à la fin du processus, juste après.
            let _ = CloseHandle(handle);
            attente == WAIT_OBJECT_0
        }
    }
}

/// Hors de Windows (tests, outils) : ni registre ni attente.
#[cfg(not(windows))]
mod systeme {
    use std::io;
    use std::time::Duration;

    pub fn oublier_demarrage() -> io::Result<bool> {
        Ok(false)
    }

    pub fn attendre_fin(_processus: u32, _delai: Duration) -> bool {
        true
    }

    pub fn commande_effacement(chemin: &std::path::Path) -> Option<String> {
        crate::desinstallation::commande_effacement(chemin, std::path::Path::new("ping"))
    }

    pub fn effacer_apres(_ligne: &str) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Windows seulement"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_retrait_declare_est_joue_et_note_meme_apres_un_echec() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let retraits: Vec<Retrait<()>> = vec![
            (
                "Règle du pare-feu",
                Box::new(|()| Err("accord refusé".to_owned())),
            ),
            ("Certificat", Box::new(|()| Ok("retiré".to_owned()))),
        ];
        let mut suivi = Suivi {
            dossier: &dossier,
            etapes: Vec::new(),
        };
        jouer_retraits(&mut suivi, &retraits, &());
        let etapes: Vec<(&str, bool, &str)> = suivi
            .etapes
            .iter()
            .map(|e| (e.etape, e.reussie, e.bilan.as_str()))
            .collect();
        assert_eq!(
            etapes,
            [
                ("Règle du pare-feu", false, "pas retiré : accord refusé"),
                ("Certificat", true, "retiré"),
            ]
        );
        let lignes = fs::read_to_string(dossier.journal()).unwrap();
        assert!(lignes.contains("Règle du pare-feu : pas retiré : accord refusé"));
        assert!(lignes.contains("Certificat : retiré"));
    }

    #[test]
    fn un_retrait_au_nom_vide_ou_deja_pris_est_refuse() {
        let retrait = |etape: &'static str| -> Retrait<()> { (etape, Box::new(|()| Ok(String::new()))) };
        assert!(verifier_retraits(&[retrait("Certificat"), retrait("Tâche")]).is_ok());
        for refuses in [
            vec![retrait("")],
            vec![retrait("Programme")],
            vec![retrait("Certificat"), retrait("Certificat")],
        ] {
            assert!(verifier_retraits(&refuses).is_err());
        }
    }

    /// La case cochée, « Plus tard », puis une désinstallation sans la case : les données doivent rester.
    #[test]
    fn une_desinstallation_sans_la_case_annule_l_effacement_demande_avant() {
        let temp = tempfile::tempdir().unwrap();
        let a_la_fermeture = AtomicBool::new(true);
        let issue = choisir_les_donnees(&a_la_fermeture, &Dossier::a(temp.path()), false, &Ok(Vec::new()));
        assert!(issue.is_none());
        assert!(!a_la_fermeture.load(Ordering::SeqCst));
    }

    #[test]
    fn l_etape_des_donnees_nomme_ce_qui_restera() {
        let garde = |nom: &str| (nom.to_owned(), "les modèles".to_owned());
        assert_eq!(effacees_sauf(&[]), "seront effacées une fois l'appli fermée");
        assert_eq!(
            effacees_sauf(&[garde("models"), garde("code")]),
            "seront effacées une fois l'appli fermée, sauf models, code"
        );
    }

    /// Le dialogue lit ces noms (`BilanDesinstallation`, dans `api.ts`).
    #[test]
    fn le_bilan_donne_a_l_interface_ce_qui_est_garde_ou_le_refus() {
        let lu = |gardes| {
            let bilan = BilanDesinstallation {
                etapes: Vec::new(),
                donnees: "dossier".to_owned(),
                a_la_fermeture: true,
                donnees_effacees: true,
                a_garder: AGarder::de(gardes),
            };
            serde_json::to_value(bilan).unwrap()["aGarder"].clone()
        };
        assert_eq!(
            lu(Ok(vec![("models".to_owned(), "les modèles".to_owned())])),
            serde_json::json!({ "garder": [{ "nom": "models", "pourquoi": "les modèles" }], "refus": null })
        );
        assert_eq!(
            lu(Err("réglages illisibles".to_owned())),
            serde_json::json!({ "garder": [], "refus": "réglages illisibles" })
        );
    }

    #[test]
    fn seule_une_appli_elevee_ouverte_en_administrateur_refuse_d_effacer_les_donnees() {
        let refus = permis(true, true).unwrap_err();
        assert!(refus.contains("double-clic"), "{refus}");
        assert_eq!(permis(true, false), Ok(()));
        assert_eq!(permis(false, true), Ok(()));
    }

    /// Pour une appli élevée, « Fermer l'appli » attend l'accord de Windows, puis la fin de la copie élevée.
    #[test]
    fn fermer_l_appli_ne_fige_pas_la_fenetre() {
        let source = include_str!("desinstallation.rs");
        let lignes: Vec<&str> = source.lines().map(str::trim).collect();
        let fonction = lignes
            .iter()
            .position(|l| l.starts_with("pub fn fermer_apres_desinstallation"))
            .unwrap();
        let attribut = lignes[fonction - 1];
        assert!(attribut.starts_with("#[tauri::command(async"), "{attribut}");
    }

    #[test]
    fn la_fenetre_fermee_pendant_l_accord_de_windows_ne_confie_pas_la_fin_deux_fois() {
        let (desinstallee, effacer) = (AtomicBool::new(true), AtomicBool::new(true));
        let (debut, accord) = (std::sync::Barrier::new(2), std::sync::Barrier::new(2));
        let confies = Mutex::new(Vec::new());
        let attendait = std::thread::scope(|fils| {
            let bouton = fils.spawn(|| {
                une_seule_fois(&desinstallee, &effacer, |donnees| {
                    confies.lock().unwrap().push(("bouton", donnees));
                    debut.wait();
                    accord.wait();
                    Ok(())
                })
            });
            debut.wait();
            let fermeture = fils.spawn(|| {
                une_seule_fois(&desinstallee, &effacer, |donnees| {
                    confies.lock().unwrap().push(("fermeture", donnees));
                    Ok(())
                })
            });
            std::thread::sleep(Duration::from_millis(50));
            let attendait = !fermeture.is_finished();
            accord.wait();
            assert_eq!(bouton.join().unwrap(), Ok(()));
            assert_eq!(fermeture.join().unwrap(), Ok(()));
            attendait
        });
        assert_eq!(*confies.lock().unwrap(), [("bouton", true)]);
        assert!(attendait, "la fermeture n'a pas attendu");
    }

    #[test]
    fn un_refus_de_windows_laisse_la_fin_a_confier() {
        let (desinstallee, effacer) = (AtomicBool::new(true), AtomicBool::new(false));
        let refus = une_seule_fois(&desinstallee, &effacer, |_| Err("refusé".to_owned()));
        assert_eq!(refus, Err("refusé".to_owned()));
        assert!(desinstallee.load(Ordering::SeqCst), "l'essai suivant la confie");
    }

    /// Une copie de l'exe dans `racine`, et ce que le journal dit d'elle une fois qu'elle a fini.
    fn journal_de_la_copie(racine: &Path, eleve: bool) -> String {
        let dossier = Dossier::a(racine);
        fs::create_dir_all(racine).unwrap();
        let exe = racine.join("depart.exe");
        fs::write(&exe, "exe").unwrap();
        let copie = desinstallation::preparer_aide(&exe, &dossier.cache()).unwrap();
        retirer_la_copie(&dossier, &copie, eleve);
        journal::lire(&dossier).pop().unwrap().bilan
    }

    #[test]
    fn un_chemin_que_cmd_ne_peut_pas_lire_laisse_la_copie_et_le_dit() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join("a&b");
        let bilan = journal_de_la_copie(&racine, false);
        let aide = desinstallation::dossier_aide(&racine.join("cache"));
        assert_eq!(
            bilan,
            format!(
                "Copie de l'exe : laissée dans {} (chemin que cmd ne peut pas lire) : supprime ce dossier à la main",
                aide.display()
            )
        );
    }

    #[test]
    fn avec_les_droits_administrateur_la_copie_reste_et_le_journal_le_dit() {
        let temp = tempfile::tempdir().unwrap();
        let bilan = journal_de_la_copie(temp.path(), true);
        assert!(
            bilan.starts_with("Copie de l'exe : laissée dans ") && bilan.contains("droits administrateur"),
            "{bilan}"
        );
    }

    /// Joué par la copie de l'exe de test que lance le test suivant, rangée dans `<données>\cache\desinstallation\` ;
    /// lancé d'ailleurs, il ne fait rien.
    #[cfg(windows)]
    #[test]
    fn la_copie_de_l_exe_de_test_finit_la_desinstallation() {
        let exe = std::env::current_exe().unwrap();
        let dossier = Dossier::a(exe.ancestors().nth(3).unwrap());
        if !desinstallation::est_l_aide(&exe, &dossier.cache()) {
            return;
        }
        // Un numéro que Windows ne donne à aucun processus : l'appli est déjà fermée.
        finir(&dossier, u32::MAX, false, &[]);
        // Un poste de CI a les droits administrateur : `finir` y laisse la copie, exprès. Le retrait s'y essaie ici.
        if super::super::installation::est_eleve() {
            retirer_la_copie(&dossier, &exe, false);
        }
    }

    /// Une vraie copie, qui tourne depuis son dossier : elle part avec lui, et le reste des données ne bouge pas.
    #[cfg(windows)]
    #[test]
    fn les_donnees_restent_la_copie_de_l_exe_part_avec_son_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        let voisin = dossier.cache_webview().join("Preferences");
        fs::create_dir_all(dossier.cache_webview()).unwrap();
        fs::write(&voisin, "{}").unwrap();
        fs::write(dossier.reglages(), "{}").unwrap();
        let exe = std::env::current_exe().unwrap();
        let copie = desinstallation::preparer_aide(&exe, &dossier.cache()).unwrap();
        let issue = Command::new(&copie)
            .args([
                "--exact",
                "fenetre::desinstallation::tests::la_copie_de_l_exe_de_test_finit_la_desinstallation",
            ])
            .current_dir(dossier.racine())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(issue.success(), "{issue}");
        // cmd attend trois secondes, puis dix de plus si un fichier est encore tenu.
        let aide = desinstallation::dossier_aide(&dossier.cache());
        let limite = std::time::Instant::now() + Duration::from_secs(30);
        while aide.exists() && std::time::Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(100));
        }
        let bilan = journal::lire(&dossier).pop().unwrap().bilan;
        assert!(!aide.exists(), "la copie est restée ; journal : {bilan}");
        assert_eq!(bilan, "Copie de l'exe : retirée du cache dans quelques secondes");
        assert!(voisin.is_file(), "le reste du cache est encore là");
        assert!(dossier.reglages().is_file());
    }
}

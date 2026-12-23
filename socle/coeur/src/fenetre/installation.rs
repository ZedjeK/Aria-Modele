//! La proposition d'installation (fenêtre « installation », vue `Installation.svelte`) : montrée au lancement d'un
//! exe hors de `programme\` (zip décompressé), avant la fenêtre de l'appli. « Installer » range l'appli dans le
//! dossier de données et la relance de là ; « Annuler » ou la croix ferment l'appli (décision 0008).

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(feature = "droits")]
use serde_json::Value;

use crate::Dossier;
use crate::installation::{self, Chemins};
use crate::{identite, journal};
use serde::Serialize;
use tauri::window::Color;
use tauri::{AppHandle, Manager, State, Theme, WebviewUrl, WebviewWindowBuilder};

use super::avant_ecriture::AvantEcriture;
use super::fermeture::Arret;
use super::{Etat, erreur_fatale, instance, raccourci};

/// L'étiquette de la fenêtre, citée par capabilities\installation.json.
pub const FENETRE_INSTALLATION: &str = "installation";

/// Ouvre la proposition d'installation.
pub fn ouvrir_fenetre(app: &AppHandle) -> tauri::Result<()> {
    let cache_webview = app.state::<Etat>().cache_webview.clone();
    WebviewWindowBuilder::new(app, FENETRE_INSTALLATION, WebviewUrl::default())
        .title(format!("Installer {}", identite::nom()))
        .inner_size(620.0, 560.0)
        .resizable(false)
        .maximizable(false)
        .center()
        // Comme la fenêtre principale : « Installer » reste à l'écran, même petit ou agrandi.
        .prevent_overflow()
        .theme(Some(Theme::Dark))
        .background_color(Color(3, 8, 18, 255))
        .data_directory(cache_webview)
        .build()?;
    Ok(())
}

/// Ce que la fenêtre affiche.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosInstallation {
    nom: &'static str,
    version: &'static str,
    dossier: String,
    /// `dossier` est réservé aux administrateurs (appli élevée en permanence, décision 0017).
    reservee: bool,
    version_installee: Option<String>,
    /// Pour une version que le socle n'a pas installée : le dossier où elle sera mise de côté, entière.
    mise_de_cote: Option<String>,
    /// Le raccourci du Bureau ; `None` si le Bureau est introuvable.
    raccourci: Option<String>,
    /// Ce qui est déjà à la place du raccourci : rien, un raccourci vers l'appli, ou vers un autre programme.
    raccourci_existant: raccourci::Existant,
}

/// L'exe installé et l'exe en cours : un raccourci vers l'un des deux est celui de l'appli.
fn exes_de_l_appli(etat: &Etat) -> Vec<PathBuf> {
    let mut exes = vec![etat.dossier.programme().join(installation::nom_exe())];
    exes.extend(std::env::current_exe().ok());
    exes
}

#[tauri::command(rename = "socle_infos_installation")]
pub fn infos_installation(app: AppHandle, etat: State<'_, Etat>) -> InfosInstallation {
    let programme = etat.dossier.programme();
    let lien = raccourci::chemin(&app);
    let exes = exes_de_l_appli(&etat);
    let exes: Vec<&Path> = exes.iter().map(PathBuf::as_path).collect();
    InfosInstallation {
        nom: identite::nom(),
        version: identite::version(),
        dossier: programme.display().to_string(),
        reservee: etat.dossier.reserve().is_some(),
        version_installee: installation::version_installee(&programme),
        mise_de_cote: Chemins::du_dossier(&etat.dossier)
            .a_mettre_de_cote()
            .map(|c| c.display().to_string()),
        raccourci_existant: lien
            .as_deref()
            .map_or(raccourci::Existant::Absent, |l| raccourci::existant(l, &exes)),
        raccourci: lien.map(|c| c.display().to_string()),
    }
}

/// Combien de temps le second lancement attend la fin de l'appli, puis réessaie de retirer le profil de WebView2.
const ATTENTE_DE_L_APPLI: std::time::Duration = std::time::Duration::from_secs(30);
const ESSAIS_DU_SECOND_LANCEMENT: u32 = 75;
const PAUSE_DU_SECOND_LANCEMENT: std::time::Duration = std::time::Duration::from_millis(200);

/// À la fermeture d'une proposition refusée : le profil de WebView2, seul reste dans les données, part avec elles.
/// WebView2 ne libère ses fichiers que quelques secondes après la fin de l'appli : un second lancement de l'exe,
/// détaché et sans fenêtre, attend cette fin puis le retire ([`retirer_apres_la_fin_de_l_appli`]). Si ce lancement
/// ne part pas, l'appli essaie elle-même un instant avant de s'arrêter.
pub fn retirer_apres_sortie(dossier: &Dossier) {
    if !installation::profil_seul_dans_les_donnees(dossier) {
        return;
    }
    let lance = std::env::current_exe().and_then(|exe| {
        installation::commande_de_retrait(&exe, std::process::id(), &std::env::temp_dir()).spawn()
    });
    if lance.is_err() {
        installation::retirer_le_profil_de_la_proposition(dossier);
    }
}

/// Le second lancement (`--retirer-profil-proposition <numéro>`) : attend la fin de l'appli qui l'a lancé, puis retire
/// le profil de WebView2 si c'est tout ce que contient le dossier de données, avec les mêmes garde-fous.
pub fn retirer_apres_la_fin_de_l_appli(dossier: &Dossier, processus: u32) {
    if super::desinstallation::attendre_fin(processus, ATTENTE_DE_L_APPLI) {
        installation::retirer_le_profil_apres(dossier, ESSAIS_DU_SECOND_LANCEMENT, PAUSE_DU_SECOND_LANCEMENT);
    }
}

/// L'appli tourne-t-elle avec les droits administrateur ? Sans fonction en option : une appli qui lance un moteur le
/// passe à `moteurs::a_lancer`. Faux hors de Windows.
#[must_use]
pub fn est_eleve() -> bool {
    systeme::est_eleve()
}

/// Ce lancement a-t-il des droits que le compte n'a pas d'ordinaire (« Exécuter en tant qu'administrateur ») ? Faux sans
/// contrôle de compte : tout ce que lance le compte a alors les mêmes.
pub(super) fn droits_empruntes() -> bool {
    systeme::type_d_elevation().map_or_else(systeme::est_eleve, |elevation| {
        elevation == TypeElevation::Complet
    })
}

/// Le type d'élévation du jeton de ce processus, tel que Windows le donne (`TOKEN_ELEVATION_TYPE`).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeElevation {
    /// Un seul jeton pour le compte. Dans un processus élevé, tout ce que lance ce compte a les droits : le contrôle de
    /// compte est désactivé, ou c'est le compte Administrateur intégré.
    Unique,
    /// Le jeton complet, après l'accord de Windows : pour ce lancement seulement.
    Complet,
    /// Le jeton réduit d'un compte administrateur : un lancement ordinaire.
    Reduit,
}

/// Le refus d'installer avec les droits administrateur, et quoi faire. `elevation` : rien si Windows ne l'a pas dite.
fn refus_avec_les_droits(elevation: Option<TypeElevation>) -> String {
    let conseil = match elevation {
        Some(TypeElevation::Unique) => {
            "Un double-clic les redonnerait : sur ce PC, le contrôle de compte de Windows est désactivé, ou tu utilises \
             le compte Administrateur intégré. Réactive le contrôle de compte et redémarre le PC, ou ouvre une session \
             avec un compte sans droits administrateur, puis relance l'exe."
        }
        Some(TypeElevation::Complet | TypeElevation::Reduit) | None => {
            "Ferme-la et relance l'exe d'un simple double-clic."
        }
    };
    format!("L'appli tourne avec les droits administrateur : l'installation se fait sans eux. {conseil}")
}

/// Installe, puis relance l'appli depuis `programme\` et arrête ce lancement. En cas d'échec, rien n'a changé et
/// le message dit pourquoi.
// Sur un fil à part : la copie ne fige pas la fenêtre.
#[tauri::command(async, rename = "socle_installer")]
pub fn installer(app: AppHandle, etat: State<'_, Etat>, raccourci: bool) -> Result<(), String> {
    // Contrat : un exe élevé ne se lance pas depuis un dossier qu'un programme sans droits peut modifier. Une
    // appli lancée normalement n'a pas besoin des droits administrateur pour se ranger dans le dossier de données.
    // Une appli élevée en permanence (décision 0017) fait l'inverse : elle s'installe avec les droits, dans
    // `Program Files`.
    let reservee = etat.dossier.reserve().is_some();
    if !reservee && systeme::est_eleve() {
        return Err(refus_avec_les_droits(systeme::type_d_elevation()));
    }
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    // L'accord est donné : l'appli convertit les données d'une ancienne version avant que quoi que ce soit ne s'écrive.
    app.state::<AvantEcriture>().jouer(&etat.dossier)?;
    // Fermer la fenêtre pendant la copie attend qu'elle ait fini.
    let arret = app.state::<Arret>();
    let _remplacement = arret.commencer_un_remplacement()?;
    let (installe, de_cote) = if reservee && !systeme::est_eleve() {
        demander_a_la_copie(&etat.dossier)?
    } else {
        ranger(&etat.dossier, &exe)?
    };
    let mut bilan = format!(
        "version {} installée dans {}",
        identite::version(),
        etat.dossier.programme().display()
    );
    if let Some(de_cote) = &de_cote {
        bilan.push_str(&format!(
            ", ancienne version gardée entière dans {}",
            de_cote.display()
        ));
    }
    if raccourci {
        let exes = exes_de_l_appli(&etat);
        let exes: Vec<&Path> = exes.iter().map(PathBuf::as_path).collect();
        let lien = raccourci::chemin(&app);
        let existait = lien
            .as_deref()
            .is_some_and(|l| raccourci::existant(l, &exes) == raccourci::Existant::ANous);
        match lien.map(|lien| raccourci::creer_ou_mettre_a_jour(&lien, &installe, &exes)) {
            Some(Ok(())) if existait => bilan.push_str(", raccourci du Bureau mis à jour"),
            Some(Ok(())) => bilan.push_str(", raccourci du Bureau créé"),
            Some(Err(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                bilan.push_str(", raccourci du Bureau laissé tel quel (il pointe vers un autre programme)");
            }
            Some(Err(e)) => {
                bilan.push_str(", raccourci non créé");
                erreur_fatale::avertir(&format!(
                    "L'appli est installée, mais le raccourci du Bureau n'a pas pu être créé : {e}"
                ));
            }
            None => bilan.push_str(", raccourci non créé (Bureau introuvable)"),
        }
    }
    journal::consigner(&etat.dossier, "installation", &bilan);
    relancer(&app, &installe)
}

/// Range l'exe et ses fichiers dans `programme\` ; pour une appli élevée, dans `Program Files`, contrôlé avant et
/// après. Rend l'exe installé et, s'il y en avait une, l'ancienne version mise de côté.
fn ranger(dossier: &Dossier, exe: &Path) -> Result<(PathBuf, Option<PathBuf>), String> {
    let reservee = dossier.reserve().is_some();
    if reservee {
        std::fs::create_dir_all(dossier.programme())
            .map_err(|e| format!("Le dossier du programme n'a pas pu être créé : {e}"))?;
        if let Some(raison) = super::non_reservee(dossier) {
            return Err(raison);
        }
    }
    let chemins = Chemins::du_dossier(dossier);
    let de_cote = chemins.a_mettre_de_cote();
    let installe = installation::installer(exe, &chemins).map_err(|e| e.0)?;
    if let Some(raison) = super::non_reservee(dossier) {
        return Err(raison);
    }
    Ok((installe, de_cote))
}

/// L'installation d'une appli élevée dont l'interface n'a pas les droits : une copie élevée de l'exe range, après
/// l'accord de Windows. Le raccourci, le journal et la relance restent à l'interface.
#[cfg(feature = "droits")]
fn demander_a_la_copie(dossier: &Dossier) -> Result<(PathBuf, Option<PathBuf>), String> {
    let reponse = super::droits::lancer_la_copie(dossier, super::droits::INSTALLER, &Value::Null)?;
    let chemin = |nom: &str| reponse.get(nom).and_then(Value::as_str).map(PathBuf::from);
    let installe = chemin("installe").ok_or_else(|| "réponse illisible de l'installation".to_owned())?;
    Ok((installe, chemin("de_cote")))
}

#[cfg(not(feature = "droits"))]
fn demander_a_la_copie(_dossier: &Dossier) -> Result<(PathBuf, Option<PathBuf>), String> {
    Err("Cette appli s'installe avec les droits administrateur : relance l'exe et accepte la demande de Windows.".to_owned())
}

/// Dans la copie élevée : range l'appli dans son dossier réservé. La demande ne porte rien : ni chemin ni choix ne
/// viennent de l'interface.
#[cfg(feature = "droits")]
pub(super) fn installer_eleve(_demande: &Value) -> Result<Value, String> {
    let dossier = super::reserver(Dossier::du_profil().map_err(|e| e.to_string())?)?;
    let exe = std::env::current_exe().map_err(|e| format!("L'exe de l'appli est introuvable : {e}"))?;
    let (installe, de_cote) = ranger(&dossier, &exe)?;
    Ok(serde_json::json!({
        "installe": installe.to_string_lossy(),
        "de_cote": de_cote.map(|c| c.to_string_lossy().into_owned()),
    }))
}

/// Lance l'exe installé et arrête celui-ci. L'appli remet d'abord en place ce qu'elle a changé
/// ([`Appli::avant_de_quitter`](super::Appli::avant_de_quitter)), tant qu'elle est encore la seule ouverte : un double-clic
/// à ce moment la ramène, il n'ouvre pas la nouvelle version à côté d'elle. Elle rend ensuite la place d'exemplaire unique,
/// que le nouveau lancement trouverait prise. Fermée entre-temps, elle ne se rouvre pas toute seule.
pub fn relancer(app: &AppHandle, exe: &Path) -> Result<(), String> {
    super::fermeture::avant_la_relance(app);
    if super::fermeture::arret_demande(app) {
        return Ok(());
    }
    tauri_plugin_single_instance::destroy(app);
    // Passé ce délai, la relance se tente quand même.
    let _ = instance::attendre_le_verrou(&app.config().identifier, instance::FIN_D_UN_SECOND_LANCEMENT);
    let mut commande = Command::new(exe);
    if let Some(dossier) = exe.parent() {
        commande.current_dir(dossier);
    }
    commande.spawn().map_err(|e| {
        super::fermeture::relance_ratee(app);
        format!(
            "L'appli est installée mais n'a pas pu être relancée : {e}. Lance-la depuis {}.",
            exe.display()
        )
    })?;
    app.exit(0);
    Ok(())
}

/// L'installation est refusée : l'appli se ferme (décision 0008), sans rien avoir écrit hors de son dossier de
/// données.
#[tauri::command(rename = "socle_refuser_installation")]
pub fn refuser_installation(app: AppHandle) {
    app.exit(0);
}

/// Ce que l'installation demande à Windows.
#[cfg(windows)]
mod systeme {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
        TokenElevationTypeDefault, TokenElevationTypeFull, TokenElevationTypeLimited,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::UI::Shell::IsUserAnAdmin;

    use super::TypeElevation;

    /// Le type d'élévation du jeton de ce processus ; rien si Windows ne le donne pas.
    #[allow(unsafe_code)]
    pub fn type_d_elevation() -> Option<TypeElevation> {
        let mut jeton = HANDLE::default();
        // SAFETY : le jeton de ce processus, ouvert en lecture et fermé plus bas ; `jeton` vit pendant l'appel.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut jeton) }.ok()?;
        let mut lu = TOKEN_ELEVATION_TYPE::default();
        let mut longueur = 0;
        // SAFETY : Windows écrit au plus la taille donnée, dans `lu`, qui vit pendant l'appel.
        let lecture = unsafe {
            GetTokenInformation(
                jeton,
                TokenElevationType,
                Some((&raw mut lu).cast()),
                u32::try_from(size_of_val(&lu)).unwrap_or(0),
                &raw mut longueur,
            )
        };
        // SAFETY : le jeton ouvert ci-dessus, fermé une seule fois.
        let _ = unsafe { CloseHandle(jeton) };
        lecture.ok()?;
        [
            (TokenElevationTypeDefault, TypeElevation::Unique),
            (TokenElevationTypeFull, TypeElevation::Complet),
            (TokenElevationTypeLimited, TypeElevation::Reduit),
        ]
        .into_iter()
        .find_map(|(de_windows, elevation)| (de_windows == lu).then_some(elevation))
    }

    /// L'appli tourne-t-elle avec les droits administrateur ?
    #[allow(unsafe_code)]
    pub fn est_eleve() -> bool {
        // SAFETY : fonction sans paramètre, qui ne fait que lire le jeton du processus.
        unsafe { IsUserAnAdmin() }.as_bool()
    }
}

/// Hors de Windows (tests, outils) : pas de droits administrateur.
#[cfg(not(windows))]
mod systeme {
    pub fn est_eleve() -> bool {
        false
    }

    pub fn type_d_elevation() -> Option<super::TypeElevation> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sans fenêtre, une relance ne se joue pas : son ordre se lit dans le code.
    #[test]
    fn la_relance_ne_laisse_pas_deux_applis_ouvertes() {
        let source = include_str!("installation.rs");
        let relancer = &source[source.find("pub fn relancer(").unwrap()..];
        let etapes = [
            "avant_la_relance(app)",
            "arret_demande(app)",
            "tauri_plugin_single_instance::destroy(app)",
            "attendre_le_verrou(",
            "commande.spawn()",
        ]
        .map(|etape| relancer.find(etape).unwrap());
        assert!(etapes.is_sorted(), "{etapes:?}");
    }

    #[test]
    fn un_double_clic_se_conseille_quand_il_perd_les_droits() {
        // Droits accordés à ce lancement, ou type que Windows n'a pas donné.
        for elevation in [Some(TypeElevation::Complet), Some(TypeElevation::Reduit), None] {
            let refus = refus_avec_les_droits(elevation);
            assert!(
                refus.ends_with("relance l'exe d'un simple double-clic."),
                "{elevation:?} : {refus}"
            );
        }
    }

    #[test]
    fn sans_controle_de_compte_un_double_clic_ne_se_conseille_pas() {
        let refus = refus_avec_les_droits(Some(TypeElevation::Unique));
        assert!(!refus.contains("simple double-clic"), "{refus}");
        assert!(refus.contains("Réactive le contrôle de compte"), "{refus}");
        assert!(refus.contains("un compte sans droits administrateur"), "{refus}");
    }

    #[cfg(windows)]
    #[test]
    fn windows_donne_le_type_d_elevation_de_ce_processus() {
        let elevation = systeme::type_d_elevation();
        // Les tests tournent sans droits sur un poste, avec un seul jeton sur la CI : le jeton réduit n'a jamais les droits.
        assert!(elevation.is_some());
        assert!(!est_eleve() || elevation != Some(TypeElevation::Reduit));
    }
}

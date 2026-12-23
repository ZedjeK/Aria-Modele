//! Les moteurs locaux partagés (décision 0009) : une version par dossier, `moteurs\<moteur>\<version>\` du dossier
//! commun, qui coexistent côte à côte. Chaque appli déclare la plage de versions qu'elle accepte ; une mise à jour
//! n'est proposée que dans cette plage ; après une mise à jour, un essai vérifie que le moteur démarre et répond, et la
//! version précédente reste en place s'il échoue. Le registre `usage.json` dit quelle appli utilise quelle version ;
//! rien ne s'efface sans demande de l'utilisateur, à qui l'on dit d'abord quelles applis s'en servent.
//!
//! Installer ou effacer une version prend le verrou de ce moteur, pas celui du dossier commun : les autres applis
//! continuent d'y écrire pendant un téléchargement de plusieurs gigaoctets.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use serde::{Deserialize, Serialize};

use crate::commun::{Commun, Verrou};
use crate::donnees::{ecrire_entier, lire_avec_patience, lire_registre};
use crate::mises_a_jour::{Version, ecrire_version, lire_version};

/// Le témoin « à l'essai », dans le dossier d'une version : posé avant qu'elle prenne sa place, retiré quand l'essai a
/// réussi. S'il reste (coupure pendant l'essai, retrait raté), la version n'est pas en service.
const TEMOIN: &str = "a-l-essai.txt";

/// Le temps laissé à un programme qui regarde le témoin pour le rendre.
const RETRAIT_DU_TEMOIN: Duration = Duration::from_secs(3);

/// Les versions acceptées d'un moteur : de `minimum` compris à `maximum` exclu (`1.4.0` ≤ v < `2.0.0`, par exemple).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plage {
    pub minimum: Version,
    pub maximum: Version,
}

impl Plage {
    /// Toutes les versions de la même version majeure, à partir de `minimum` : une version majeure attend une version
    /// de l'appli qui l'a validée.
    pub fn majeure(minimum: Version) -> Self {
        Self {
            minimum,
            maximum: (minimum.0 + 1, 0, 0),
        }
    }

    pub fn contient(&self, version: Version) -> bool {
        self.minimum <= version && version < self.maximum
    }
}

/// Un nom de moteur sûr pour un nom de dossier : lettres minuscules, chiffres et tirets.
fn nom_valide(moteur: &str) -> bool {
    !moteur.is_empty()
        && moteur.len() <= 40
        && moteur
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn dossier_moteur(commun: &Commun, moteur: &str) -> Result<PathBuf, String> {
    if !nom_valide(moteur) {
        return Err(format!("nom de moteur refusé : « {moteur} »"));
    }
    Ok(commun.moteurs().join(moteur))
}

fn a_l_essai(version: &Path) -> bool {
    version.join(TEMOIN).exists()
}

/// Cette version est-elle installée, son essai réussi ?
fn en_service(version: &Path) -> bool {
    version.is_dir() && !a_l_essai(version)
}

/// Les versions installées d'un moteur, de la plus ancienne à la plus récente. Un dossier en cours d'installation
/// (`.tmp`), une version dont l'essai n'a pas réussi ou un nom qui n'est pas une version ne comptent pas.
pub fn versions(commun: &Commun, moteur: &str) -> Vec<Version> {
    let Ok(dossier) = dossier_moteur(commun, moteur) else {
        return Vec::new();
    };
    let mut trouvees: Vec<Version> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !a_l_essai(&e.path()))
        .filter_map(|e| lire_version(&e.file_name().to_string_lossy()))
        .collect();
    trouvees.sort_unstable();
    trouvees
}

/// La version la plus récente installée dans la plage, et son dossier.
pub fn choisir(commun: &Commun, moteur: &str, plage: Plage) -> Option<(Version, PathBuf)> {
    let version = versions(commun, moteur)
        .into_iter()
        .rev()
        .find(|v| plage.contient(*v))?;
    let dossier = dossier_moteur(commun, moteur).ok()?.join(ecrire_version(version));
    Some((version, dossier))
}

/// Le dossier d'où lancer le moteur. Une appli élevée ne lance rien depuis le dossier commun, que n'importe quel
/// programme de l'utilisateur peut modifier : elle garde ses moteurs dans son propre dossier protégé.
/// `eleve` se lit par `fenetre::installation::est_eleve()`.
///
/// # Errors
/// L'appli tourne élevée, ou aucune version installée n'est dans la plage.
pub fn a_lancer(
    commun: &Commun,
    moteur: &str,
    plage: Plage,
    eleve: bool,
) -> Result<(Version, PathBuf), String> {
    if eleve {
        return Err(
            "une appli élevée ne lance pas de moteur depuis le dossier commun : elle garde les siens dans son \
             propre dossier protégé"
                .to_owned(),
        );
    }
    choisir(commun, moteur, plage).ok_or_else(|| {
        format!(
            "aucune version de {moteur} entre {} et {} (exclue) n'est installée",
            ecrire_version(plage.minimum),
            ecrire_version(plage.maximum)
        )
    })
}

/// Ce qu'une mise à jour a donné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// La nouvelle version est installée et a passé l'essai.
    Installee(PathBuf),
    /// Hors de la plage de l'appli : rien n'a été fait.
    HorsPlage,
    /// Déjà installée : rien n'a été fait.
    DejaLa(PathBuf),
    /// L'essai a échoué : la nouvelle version est retirée, ou reste hors de service si un fichier encore ouvert
    /// l'empêche de partir ; la précédente reste en place.
    EssaiRate(String),
}

/// Prend le verrou d'un moteur : une seule appli à la fois en installe ou en efface une version.
fn verrouiller_moteur(commun: &Commun, appli: &str, moteur: &str) -> Result<Verrou, String> {
    commun.verrouiller_dossier(&dossier_moteur(commun, moteur)?, appli, |par| {
        format!("{par} installe ou efface une version de {moteur} en ce moment : réessaie dans un moment")
    })
}

/// Un nom libre à côté d'une version, pour l'installer ou l'écarter : `<version>-<processus>-<n>.tmp`. Aucun socle ne le
/// prend pour une version, et un socle plus ancien, qui travaille dans `<version>.tmp`, n'y touche pas.
fn provisoire(dossier: &Path, version: &str) -> PathBuf {
    let mut n = 0;
    loop {
        let chemin = dossier.join(format!("{version}-{}-{n}.tmp", std::process::id()));
        if !chemin.exists() {
            return chemin;
        }
        n += 1;
    }
}

/// Renomme un dossier à effacer, et rend son nouveau chemin. Tout ou rien : effacé sur place, un dossier dont un
/// fichier est ouvert resterait à moitié vide, peut-être sans son témoin.
fn ecarter(dossier: &Path, nom: &str) -> io::Result<PathBuf> {
    let ecarte = provisoire(dossier, nom.trim_end_matches(".tmp"));
    fs::rename(dossier.join(nom), &ecarte)?;
    Ok(ecarte)
}

/// Retire ce que des installations interrompues ont laissé. Au mieux : ce qui ne part pas reste hors de service.
/// L'appelant tient le verrou du moteur : aucune appli à ce socle n'y travaille.
fn retirer_les_restes(commun: &Commun, appli: &str, dossier: &Path) {
    let noms: Vec<String> = fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let est_version = |nom: &str| lire_version(nom).is_some();
    let mut anciens = Vec::new();
    let mut a_effacer = Vec::new();
    for nom in &noms {
        match nom.strip_suffix(".tmp") {
            None if est_version(nom) && a_l_essai(&dossier.join(nom)) => {
                a_effacer.extend(ecarter(dossier, nom))
            }
            Some(base) if est_version(base) => anciens.push(nom),
            Some(base)
                if base
                    .split_once('-')
                    .is_some_and(|(version, _)| est_version(version)) =>
            {
                a_effacer.push(dossier.join(nom));
            }
            _ => {}
        }
    }
    // `<version>.tmp` est à un socle plus ancien, qui tient le verrou commun tant qu'il y travaille.
    if !anciens.is_empty()
        && let Ok(_verrou) = commun.verrouiller(appli)
    {
        a_effacer.extend(anciens.into_iter().flat_map(|nom| ecarter(dossier, nom)));
    }
    for reste in a_effacer {
        let _ = fs::remove_dir_all(reste);
    }
}

/// Met le dossier de travail à la place de la version, avec le témoin « à l'essai ».
fn mettre_a_l_essai(appli: &str, travail: &Path, cible: &Path) -> Result<(), String> {
    let temoin = travail.join(TEMOIN);
    let texte = format!(
        "{appli} met cette version à l'essai : aucune appli ne s'en sert tant qu'il n'a pas réussi.\r\n"
    );
    fs::write(&temoin, texte).map_err(|e| format!("{} : {e}", temoin.display()))?;
    fs::rename(travail, cible).map_err(|e| format!("{} : {e}", cible.display()))
}

/// Retire le témoin « à l'essai » : la version entre en service. Un antivirus peut tenir ce fichier un instant ; mieux
/// vaut l'attendre que refaire un téléchargement de plusieurs gigaoctets.
fn mettre_en_service(version: &Path) -> io::Result<()> {
    let limite = Instant::now() + RETRAIT_DU_TEMOIN;
    loop {
        match fs::remove_file(version.join(TEMOIN)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) if Instant::now() < limite => thread::sleep(Duration::from_millis(50)),
            fini => return fini,
        }
    }
}

/// Installe la version `nouvelle` d'un moteur à côté des autres, si elle est dans la plage : `installer` remplit le
/// dossier de travail (téléchargement vérifié, décompression), puis `essayer` vérifie que le moteur démarre et
/// répond, à sa place définitive. Rien n'est remplacé : les versions précédentes restent, et un essai raté retire
/// seulement la nouvelle. Une version dont l'essai n'a pas abouti, même coupé par un arrêt du PC, n'est ni choisie ni
/// « déjà là » : l'installation suivante la retire et recommence.
///
/// Seul le verrou de ce moteur est pris. Ne tiens pas celui du dossier commun pendant l'appel.
///
/// # Errors
/// Une autre appli installe ou efface une version de ce moteur, l'installation ou le rangement échouent, ou la version
/// essayée ne se met pas en service. Les versions déjà en service n'ont pas changé.
pub fn mettre_a_jour(
    commun: &Commun,
    appli: &str,
    moteur: &str,
    plage: Plage,
    nouvelle: Version,
    installer: impl FnOnce(&Path) -> Result<(), String>,
    essayer: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Issue, String> {
    if !plage.contient(nouvelle) {
        return Ok(Issue::HorsPlage);
    }
    let dossier = dossier_moteur(commun, moteur)?;
    let version = ecrire_version(nouvelle);
    let cible = dossier.join(&version);
    if en_service(&cible) {
        return Ok(Issue::DejaLa(cible));
    }
    let _verrou = verrouiller_moteur(commun, appli, moteur)?;
    // Une autre appli a pu l'installer pendant l'attente du verrou.
    if en_service(&cible) {
        return Ok(Issue::DejaLa(cible));
    }
    retirer_les_restes(commun, appli, &dossier);
    if cible.exists() {
        return Err(format!(
            "{} est resté d'un essai qui n'a pas abouti et ne se retire pas : ferme ce qui s'en sert, puis réessaie",
            cible.display()
        ));
    }
    let travail = provisoire(&dossier, &version);
    fs::create_dir(&travail).map_err(|e| format!("{} : {e}", travail.display()))?;
    if let Err(e) = installer(&travail).and_then(|()| mettre_a_l_essai(appli, &travail, &cible)) {
        let _ = fs::remove_dir_all(&travail);
        // Un socle plus ancien ne connaît pas le verrou du moteur : il a pu poser la même version entre-temps.
        return if en_service(&cible) {
            Ok(Issue::DejaLa(cible))
        } else {
            Err(e)
        };
    }
    match essayer(&cible) {
        Ok(()) => {
            mettre_en_service(&cible).map_err(|e| {
                format!(
                    "{} a réussi son essai mais ne se met pas en service, réessaie : {e}",
                    cible.display()
                )
            })?;
            Ok(Issue::Installee(cible))
        }
        Err(raison) => {
            // Seule la version qui vient d'être posée part : les précédentes n'ont pas bougé. Si elle ne part pas,
            // son témoin la garde hors de service.
            if let Ok(ecartee) = ecarter(&dossier, &version) {
                let _ = fs::remove_dir_all(ecartee);
            }
            Ok(Issue::EssaiRate(raison))
        }
    }
}

/// Le registre commun : moteur → version → applis, et modèle → applis.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registre {
    #[serde(default)]
    pub moteurs: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
    #[serde(default)]
    pub modeles: BTreeMap<String, BTreeSet<String>>,
}

/// Où va un registre abîmé, une seule fois, avant que le neuf prenne sa place.
const REGISTRE_ILLISIBLE: &str = "usage.illisible.json";

/// Le registre ; vide s'il manque ou ne se lit pas.
pub fn registre(commun: &Commun) -> Registre {
    lire_registre(&commun.registre(), None).unwrap_or_default()
}

fn modifier_registre(
    commun: &Commun,
    appli: &str,
    modifier: impl FnOnce(&mut Registre),
) -> Result<(), String> {
    let _verrou = commun.verrouiller(appli)?;
    let chemin = commun.registre();
    // Tenu par un autre programme, il n'est pas vide : l'écrire effacerait ce que les autres applis ont déclaré.
    let mut lu = lire_registre(&chemin, Some(REGISTRE_ILLISIBLE))
        .map_err(|e| format!("lecture de {} : {e}", chemin.display()))?;
    modifier(&mut lu);
    let texte = serde_json::to_string_pretty(&lu).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin, texte.as_bytes()).map_err(|e| e.to_string())
}

/// Note que l'appli utilise cette version du moteur (et plus les autres).
///
/// # Errors
/// Le verrou ou l'écriture du registre échouent.
pub fn declarer_moteur(commun: &Commun, appli: &str, moteur: &str, version: Version) -> Result<(), String> {
    dossier_moteur(commun, moteur)?;
    modifier_registre(commun, appli, |registre| {
        let versions = registre.moteurs.entry(moteur.to_owned()).or_default();
        for applis in versions.values_mut() {
            applis.remove(appli);
        }
        versions.retain(|_, applis| !applis.is_empty());
        versions
            .entry(ecrire_version(version))
            .or_default()
            .insert(appli.to_owned());
    })
}

/// Note que l'appli utilise ce modèle (nom de fichier dans `modeles\`).
///
/// # Errors
/// Le verrou ou l'écriture du registre échouent.
pub fn declarer_modele(commun: &Commun, appli: &str, modele: &str) -> Result<(), String> {
    modifier_registre(commun, appli, |registre| {
        registre
            .modeles
            .entry(modele.to_owned())
            .or_default()
            .insert(appli.to_owned());
    })
}

/// Note que l'appli ne se sert plus de ce modèle : elle l'a supprimé, ou en utilise un autre. Sinon, les autres applis
/// diraient toujours qu'elle s'en sert. Rien n'est écrit si elle ne l'avait pas déclaré.
///
/// # Errors
/// Le verrou, la lecture ou l'écriture du registre échouent.
pub fn oublier_modele(commun: &Commun, appli: &str, modele: &str) -> Result<(), String> {
    if !utilisateurs_du_modele(commun, modele)?.iter().any(|a| a == appli) {
        return Ok(());
    }
    modifier_registre(commun, appli, |registre| {
        if let Some(applis) = registre.modeles.get_mut(modele) {
            applis.remove(appli);
            if applis.is_empty() {
                registre.modeles.remove(modele);
            }
        }
    })
}

/// Les applis qui se servent de ce modèle, nommé comme pour [`declarer_modele`]. À montrer avant de le supprimer : un
/// modèle ne s'efface que sur demande, après avoir dit quelles applis s'en servent.
///
/// # Errors
/// Le registre ne se lit pas : on ne sait pas qui s'en sert, ce qui ne veut pas dire personne.
pub fn utilisateurs_du_modele(commun: &Commun, modele: &str) -> Result<Vec<String>, String> {
    let connu = registre_connu(commun).map_err(|e| {
        format!("{modele} : on ne sait pas quelles applis s'en servent, le registre ne se lit pas ({e})")
    })?;
    Ok(connu
        .modeles
        .get(modele)
        .map(|applis| applis.iter().cloned().collect())
        .unwrap_or_default())
}

/// Les applis qui utilisent cette version du moteur.
pub fn utilisateurs(commun: &Commun, moteur: &str, version: Version) -> Vec<String> {
    utilisateurs_dans(&registre(commun), moteur, version)
}

fn utilisateurs_dans(registre: &Registre, moteur: &str, version: Version) -> Vec<String> {
    registre
        .moteurs
        .get(moteur)
        .and_then(|versions| versions.get(&ecrire_version(version)))
        .map(|applis| applis.iter().cloned().collect())
        .unwrap_or_default()
}

/// Le registre, pour décider d'un effacement : tenu ou abîmé, il n'est pas vide, on ne sait pas qui se sert de quoi.
fn registre_connu(commun: &Commun) -> Result<Registre, String> {
    match lire_avec_patience(&commun.registre(), thread::sleep) {
        Ok(Some(octets)) => serde_json::from_slice(&octets).map_err(|e| e.to_string()),
        Ok(None) => Ok(Registre::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// Efface une version d'un moteur, sur demande de l'utilisateur. `confirme` dit qu'il a vu la liste des applis qui
/// s'en servent (voir [`utilisateurs`]) : sans elle, rien n'est effacé si une autre appli que `appli` s'en sert.
///
/// # Errors
/// Une autre appli s'en sert, ou le registre ne se lit pas, et l'utilisateur n'a pas confirmé ; une autre appli installe
/// ou efface une version de ce moteur ; l'effacement échoue.
pub fn effacer(
    commun: &Commun,
    appli: &str,
    moteur: &str,
    version: Version,
    confirme: bool,
) -> Result<(), String> {
    if !confirme {
        let connu = registre_connu(commun).map_err(|e| {
            let version = ecrire_version(version);
            format!("{moteur} {version} : on ne sait pas quelles applis s'en servent, le registre ne se lit pas ({e})")
        })?;
        let mut autres = utilisateurs_dans(&connu, moteur, version);
        autres.retain(|a| a != appli);
        if !autres.is_empty() {
            let version = ecrire_version(version);
            return Err(format!("{moteur} {version} sert aussi à : {}", autres.join(", ")));
        }
    }
    let version = ecrire_version(version);
    let dossier = dossier_moteur(commun, moteur)?;
    let installee = dossier.join(&version);
    // Sans dossier de ce moteur, rien à effacer : ne pas en créer un pour y poser le verrou.
    if dossier.is_dir() {
        let _verrou = verrouiller_moteur(commun, appli, moteur)?;
        if installee.is_dir() {
            ecarter(&dossier, &version)
                .and_then(fs::remove_dir_all)
                .map_err(|e| format!("{} : {e}", installee.display()))?;
        }
    }
    modifier_registre(commun, appli, |registre| {
        if let Some(versions) = registre.moteurs.get_mut(moteur) {
            versions.remove(&version);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(commun: &Commun, moteur: &str, version: &str) {
        fs::create_dir_all(commun.moteurs().join(moteur).join(version)).unwrap();
    }

    #[test]
    fn la_plage_garde_la_version_majeure() {
        let plage = Plage::majeure((1, 4, 0));
        assert!(plage.contient((1, 4, 0)) && plage.contient((1, 9, 3)));
        assert!(!plage.contient((1, 3, 9)) && !plage.contient((2, 0, 0)));
    }

    #[test]
    fn le_choix_prend_la_plus_recente_dans_la_plage() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        for v in ["1.2.0", "1.10.1", "2.0.0", "pas-une-version", "1.11.0.tmp"] {
            poser(&commun, "llama", v);
        }
        assert_eq!(versions(&commun, "llama"), [(1, 2, 0), (1, 10, 1), (2, 0, 0)]);
        let (version, dossier) = choisir(&commun, "llama", Plage::majeure((1, 0, 0))).unwrap();
        assert_eq!(version, (1, 10, 1));
        assert!(dossier.ends_with("1.10.1"));
        assert!(choisir(&commun, "llama", Plage::majeure((3, 0, 0))).is_none());
        assert!(a_lancer(&commun, "llama", Plage::majeure((1, 0, 0)), true).is_err());
        assert!(versions(&commun, "../x").is_empty());
    }

    #[test]
    fn une_mise_a_jour_hors_plage_ou_ratee_ne_touche_a_rien() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        poser(&commun, "llama", "1.2.0");
        let plage = Plage::majeure((1, 0, 0));
        let hors = mettre_a_jour(
            &commun,
            "Aria-Essai",
            "llama",
            plage,
            (2, 0, 0),
            |_| Ok(()),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(hors, Issue::HorsPlage);
        let ratee = mettre_a_jour(
            &commun,
            "Aria-Essai",
            "llama",
            plage,
            (1, 3, 0),
            |d| fs::write(d.join("llama.exe"), "x").map_err(|e| e.to_string()),
            |_| Err("ne répond pas".to_owned()),
        )
        .unwrap();
        assert_eq!(ratee, Issue::EssaiRate("ne répond pas".to_owned()));
        assert_eq!(versions(&commun, "llama"), [(1, 2, 0)]);
        let reussie = mettre_a_jour(
            &commun,
            "Aria-Essai",
            "llama",
            plage,
            (1, 3, 0),
            |d| fs::write(d.join("llama.exe"), "x").map_err(|e| e.to_string()),
            |d| {
                if d.join("llama.exe").is_file() {
                    Ok(())
                } else {
                    Err("absent".to_owned())
                }
            },
        )
        .unwrap();
        assert!(matches!(reussie, Issue::Installee(_)));
        assert_eq!(versions(&commun, "llama"), [(1, 2, 0), (1, 3, 0)]);
    }

    #[test]
    fn rien_ne_s_efface_sans_dire_qui_s_en_sert() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        poser(&commun, "llama", "1.2.0");
        declarer_moteur(&commun, "Aria-Studio", "llama", (1, 2, 0)).unwrap();
        declarer_moteur(&commun, "Aria-MD", "llama", (1, 2, 0)).unwrap();
        declarer_modele(&commun, "Aria-MD", "qwen.gguf").unwrap();
        assert_eq!(
            utilisateurs(&commun, "llama", (1, 2, 0)),
            ["Aria-MD", "Aria-Studio"]
        );
        let refus = effacer(&commun, "Aria-MD", "llama", (1, 2, 0), false).unwrap_err();
        assert!(refus.contains("Aria-Studio"), "{refus}");
        assert!(commun.moteurs().join("llama").join("1.2.0").is_dir());
        effacer(&commun, "Aria-MD", "llama", (1, 2, 0), true).unwrap();
        assert!(!commun.moteurs().join("llama").join("1.2.0").exists());
        assert!(utilisateurs(&commun, "llama", (1, 2, 0)).is_empty());
        assert!(registre(&commun).modeles["qwen.gguf"].contains("Aria-MD"));
    }

    #[test]
    fn une_appli_ne_declare_qu_une_version_a_la_fois() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        declarer_moteur(&commun, "Aria-MD", "llama", (1, 2, 0)).unwrap();
        declarer_moteur(&commun, "Aria-MD", "llama", (1, 3, 0)).unwrap();
        assert!(utilisateurs(&commun, "llama", (1, 2, 0)).is_empty());
        assert_eq!(utilisateurs(&commun, "llama", (1, 3, 0)), ["Aria-MD"]);
    }

    /// Une attente courte : dans ces tests, un verrou pris le reste.
    const COURTE: Duration = Duration::from_millis(200);

    /// Installe `llama` 1.3.0 au nom de `appli`.
    fn installer(
        commun: &Commun,
        appli: &str,
        essayer: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Issue, String> {
        let remplir = |d: &Path| fs::write(d.join("llama.exe"), "x").map_err(|e| e.to_string());
        let plage = Plage::majeure((1, 0, 0));
        mettre_a_jour(commun, appli, "llama", plage, (1, 3, 0), remplir, essayer)
    }

    /// Un fichier du moteur tenu ouvert sans partage : son dossier ne se renomme pas, et ne s'efface pas.
    #[cfg(windows)]
    fn tenir(fichier: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(fichier)
            .unwrap()
    }

    #[test]
    fn pendant_une_installation_les_autres_applis_ecrivent() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let ecrire = |_: &Path| {
            declarer_modele(&commun, "Aria-MD", "qwen.gguf")?;
            #[cfg(feature = "carte-graphique")]
            drop(crate::carte_graphique::declarer(&commun, "Aria-MD", 2000)?);
            Ok(())
        };
        let plage = Plage::majeure((1, 0, 0));
        let issue = mettre_a_jour(&commun, "Aria-Studio", "llama", plage, (1, 3, 0), ecrire, ecrire);
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
        declarer_moteur(&commun, "Aria-Studio", "llama", (1, 3, 0)).unwrap();
        assert!(registre(&commun).modeles["qwen.gguf"].contains("Aria-MD"));
    }

    /// Un antivirus regarde le témoin au moment de le retirer : on l'attend, au lieu de tout retélécharger.
    #[cfg(windows)]
    #[test]
    fn un_temoin_tenu_un_instant_n_empeche_pas_la_mise_en_service() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let issue = installer(&commun, "Aria-Studio", |d| {
            let regarde = tenir(&d.join(TEMOIN));
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                drop(regarde);
            });
            Ok(())
        });
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
        assert_eq!(versions(&commun, "llama"), [(1, 3, 0)]);
    }

    #[cfg(windows)]
    #[test]
    fn une_version_ratee_qui_ne_part_pas_n_est_pas_choisie() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        poser(&commun, "llama", "1.2.0");
        let mut tenu = None;
        let ratee = installer(&commun, "Aria-Studio", |d| {
            tenu = Some(tenir(&d.join("llama.exe")));
            Err("ne répond pas".to_owned())
        });
        assert_eq!(ratee, Ok(Issue::EssaiRate("ne répond pas".to_owned())));
        assert!(commun.moteurs().join("llama").join("1.3.0").is_dir());
        assert_eq!(versions(&commun, "llama"), [(1, 2, 0)]);
        let (version, _) = choisir(&commun, "llama", Plage::majeure((1, 0, 0))).unwrap();
        assert_eq!(version, (1, 2, 0));
    }

    #[cfg(windows)]
    #[test]
    fn une_version_ratee_qui_ne_part_pas_n_est_pas_deja_la() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let mut tenu = None;
        installer(&commun, "Aria-Studio", |d| {
            tenu = Some(tenir(&d.join("llama.exe")));
            Err("ne répond pas".to_owned())
        })
        .unwrap();
        // Toujours tenue : rien ne s'installe par-dessus, et l'erreur dit quel dossier gêne.
        let refus = installer(&commun, "Aria-Studio", |_| Ok(())).unwrap_err();
        assert!(refus.contains("1.3.0"), "{refus}");
        drop(tenu);
        let issue = installer(&commun, "Aria-Studio", |_| Ok(()));
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
        assert_eq!(versions(&commun, "llama"), [(1, 3, 0)]);
    }

    /// Le test se relance lui-même, dans un dossier où il se reconnaît comme l'enfant : son père le tue en plein essai.
    #[cfg(windows)]
    #[test]
    fn une_version_laissee_a_l_essai_par_une_coupure_est_reinstallee() {
        const MOI: &str = "moteurs::tests::une_version_laissee_a_l_essai_par_une_coupure_est_reinstallee";
        let de_l_enfant = Path::new("dossier-commun-de-l-enfant");
        if de_l_enfant.is_dir() {
            let _ = installer(&Commun::a(de_l_enfant), "Aria-Enfant", |d| {
                fs::write(d.join("essai-commence"), "").unwrap();
                thread::sleep(Duration::from_secs(60));
                Ok(())
            });
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(de_l_enfant);
        fs::create_dir(&racine).unwrap();
        let commun = Commun::a(racine).attendre_au_plus(COURTE);
        let commence = commun
            .moteurs()
            .join("llama")
            .join("1.3.0")
            .join("essai-commence");
        let mut enfant = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", MOI])
            .current_dir(temp.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let limite = Instant::now() + Duration::from_secs(20);
        while !commence.exists() && Instant::now() < limite {
            thread::sleep(Duration::from_millis(20));
        }
        let essai_en_cours = commence.exists();
        enfant.kill().unwrap();
        enfant.wait().unwrap();
        assert!(essai_en_cours);
        assert!(versions(&commun, "llama").is_empty());
        let issue = installer(&commun, "Aria-MD", |_| Ok(()));
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
        assert!(!commence.exists(), "la version coupée est repartie de zéro");
        assert_eq!(versions(&commun, "llama"), [(1, 3, 0)]);
    }

    #[test]
    fn deux_applis_n_installent_pas_le_meme_moteur_en_meme_temps() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let mut seconde = None;
        let premiere = installer(&commun, "Aria-Studio", |_| {
            seconde = Some(installer(&commun, "Aria-MD", |_| Ok(())));
            Ok(())
        });
        assert!(matches!(premiere, Ok(Issue::Installee(_))), "{premiere:?}");
        let refus = seconde.unwrap().unwrap_err();
        assert!(refus.contains("Aria-Studio"), "{refus}");
    }

    #[test]
    fn la_seconde_installation_trouve_la_version_deja_la() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(Duration::from_secs(20));
        let (commencee, a_commence) = std::sync::mpsc::channel();
        let autre = commun.clone();
        let seconde = thread::spawn(move || {
            a_commence.recv().unwrap();
            let plage = Plage::majeure((1, 0, 0));
            let rien = |_: &Path| -> Result<(), String> { panic!("rien à réinstaller") };
            mettre_a_jour(&autre, "Aria-MD", "llama", plage, (1, 3, 0), rien, rien)
        });
        let premiere = installer(&commun, "Aria-Studio", |_| {
            commencee.send(()).unwrap();
            thread::sleep(Duration::from_millis(150));
            Ok(())
        });
        assert!(matches!(premiere, Ok(Issue::Installee(_))), "{premiere:?}");
        let seconde = seconde.join().unwrap();
        assert!(matches!(seconde, Ok(Issue::DejaLa(_))), "{seconde:?}");
    }

    #[test]
    fn un_modele_dont_l_appli_ne_se_sert_plus_ne_la_nomme_plus() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        for appli in ["Aria Atrium", "Aria Studio"] {
            declarer_modele(&commun, appli, "llm/qwen.gguf").unwrap();
        }
        declarer_modele(&commun, "Aria Studio", "voix").unwrap();
        oublier_modele(&commun, "Aria Studio", "llm/qwen.gguf").unwrap();
        let reste = utilisateurs_du_modele(&commun, "llm/qwen.gguf").unwrap();
        assert_eq!(reste, ["Aria Atrium"]);
        assert_eq!(utilisateurs_du_modele(&commun, "voix").unwrap(), ["Aria Studio"]);
        oublier_modele(&commun, "Aria Atrium", "llm/qwen.gguf").unwrap();
        assert!(!registre(&commun).modeles.contains_key("llm/qwen.gguf"));
    }

    #[test]
    fn oublier_un_modele_jamais_declare_n_ecrit_rien() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path().join(".Aria"));
        assert_eq!(oublier_modele(&commun, "Aria-Essai", "qwen.gguf"), Ok(()));
        assert!(!commun.racine().exists());
    }

    #[test]
    fn un_registre_abime_ne_veut_pas_dire_que_personne_ne_se_sert_du_modele() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        fs::write(commun.registre(), "{ coupé").unwrap();
        let refus = utilisateurs_du_modele(&commun, "qwen.gguf").unwrap_err();
        assert!(refus.contains("on ne sait pas quelles applis"), "{refus}");
        assert!(oublier_modele(&commun, "Aria-Essai", "qwen.gguf").is_err());
        assert_eq!(fs::read_to_string(commun.registre()).unwrap(), "{ coupé");
    }

    /// Un antivirus tient le registre : il n'est pas vide, et les déclarations des autres applis y restent.
    #[cfg(windows)]
    #[test]
    fn un_registre_tenu_par_un_autre_programme_garde_les_autres_applis() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        poser(&commun, "llama", "1.2.0");
        declarer_moteur(&commun, "Aria-Atrium", "llama", (1, 2, 0)).unwrap();
        let avant = fs::read(commun.registre()).unwrap();
        let tenu = crate::donnees::tenir(&commun.registre()).unwrap();
        assert!(declarer_modele(&commun, "Aria-Essai", "qwen.gguf").is_err());
        let refus = effacer(&commun, "Aria-Essai", "llama", (1, 2, 0), false).unwrap_err();
        drop(tenu);
        assert!(refus.contains("on ne sait pas quelles applis"), "{refus}");
        assert_eq!(fs::read(commun.registre()).unwrap(), avant);
        assert!(commun.moteurs().join("llama").join("1.2.0").is_dir());
    }

    #[test]
    fn un_registre_abime_se_met_de_cote_et_ne_laisse_rien_effacer_sans_confirmation() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        poser(&commun, "llama", "1.2.0");
        fs::write(commun.registre(), "{ coupé").unwrap();
        assert!(effacer(&commun, "Aria-Essai", "llama", (1, 2, 0), false).is_err());
        assert!(commun.moteurs().join("llama").join("1.2.0").is_dir());
        effacer(&commun, "Aria-Essai", "llama", (1, 2, 0), true).unwrap();
        assert!(!commun.moteurs().join("llama").join("1.2.0").exists());
        let cote = temp.path().join("usage.illisible.json");
        assert_eq!(fs::read_to_string(cote).unwrap(), "{ coupé");
        assert_eq!(registre(&commun), Registre::default());
    }

    /// Une appli qui range un modèle sous le verrou commun le déclare avant de le rendre.
    #[test]
    fn une_appli_declare_un_modele_sous_le_verrou_qu_elle_tient() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let _verrou = commun.verrouiller("Aria-Studio").unwrap();
        assert_eq!(declarer_modele(&commun, "Aria-Studio", "voix"), Ok(()));
        assert!(declarer_modele(&commun, "Aria-MD", "voix").is_err());
    }

    #[test]
    fn rien_ne_s_efface_pendant_l_installation_d_une_autre_appli() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        poser(&commun, "llama", "1.2.0");
        let mut effacement = Ok(());
        installer(&commun, "Aria-Studio", |_| {
            effacement = effacer(&commun, "Aria-MD", "llama", (1, 2, 0), true);
            Ok(())
        })
        .unwrap();
        let refus = effacement.unwrap_err();
        assert!(refus.contains("Aria-Studio"), "{refus}");
        assert_eq!(versions(&commun, "llama"), [(1, 2, 0), (1, 3, 0)]);
    }

    #[cfg(windows)]
    #[test]
    fn une_version_ouverte_ne_s_efface_pas_a_moitie() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        poser(&commun, "llama", "1.2.0");
        let version = commun.moteurs().join("llama").join("1.2.0");
        fs::write(version.join("a.dll"), "x").unwrap();
        fs::write(version.join("llama.exe"), "x").unwrap();
        let tenu = tenir(&version.join("llama.exe"));
        effacer(&commun, "Aria-MD", "llama", (1, 2, 0), true).unwrap_err();
        assert!(version.join("a.dll").is_file());
        drop(tenu);
        effacer(&commun, "Aria-MD", "llama", (1, 2, 0), true).unwrap();
        assert!(!version.exists());
    }

    #[cfg(windows)]
    #[test]
    fn un_temoin_qui_ne_part_pas_n_est_pas_un_succes() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        let mut tenu = None;
        let refus = installer(&commun, "Aria-Studio", |d| {
            tenu = Some(tenir(&d.join(TEMOIN)));
            Ok(())
        })
        .unwrap_err();
        assert!(refus.contains("1.3.0"), "{refus}");
        assert!(versions(&commun, "llama").is_empty());
        drop(tenu);
        let issue = installer(&commun, "Aria-Studio", |_| Ok(()));
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
    }

    /// Une coupure de courant peut laisser le fichier du verrou, que plus personne ne tient.
    #[cfg(windows)]
    #[test]
    fn un_verrou_de_moteur_laisse_par_une_coupure_est_repris_aussitot() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        poser(&commun, "llama", "1.2.0");
        fs::write(commun.moteurs().join("llama").join("verrou"), "Aria-MD").unwrap();
        let issue = installer(&commun, "Aria-Studio", |_| Ok(()));
        assert!(matches!(issue, Ok(Issue::Installee(_))), "{issue:?}");
    }

    /// Un socle plus ancien installe dans `<version>.tmp`, sous le verrou commun, sans connaître celui du moteur.
    #[test]
    fn les_restes_partent_sauf_celui_d_un_socle_plus_ancien_au_travail() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path()).attendre_au_plus(COURTE);
        for reste in ["1.2.0-1-0.tmp", "1.4.0.tmp", "autre-chose.tmp"] {
            poser(&commun, "llama", reste);
        }
        let present = |nom: &str| commun.moteurs().join("llama").join(nom).exists();
        let son_verrou = temp.path().join("verrou");
        fs::write(&son_verrou, "Aria-JDR").unwrap();
        installer(&commun, "Aria-Studio", |_| Ok(())).unwrap();
        assert!(!present("1.2.0-1-0.tmp") && present("1.4.0.tmp"));
        // Il a rendu le verrou sans finir : ce dossier est abandonné.
        fs::remove_file(&son_verrou).unwrap();
        effacer(&commun, "Aria-Studio", "llama", (1, 3, 0), true).unwrap();
        installer(&commun, "Aria-Studio", |_| Ok(())).unwrap();
        assert!(!present("1.4.0.tmp") && present("autre-chose.tmp"));
    }

    #[test]
    fn une_version_posee_entre_temps_par_un_socle_plus_ancien_est_deja_la() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let dossier = commun.moteurs().join("llama");
        let cible = dossier.join("1.3.0");
        let remplir = |d: &Path| {
            fs::write(d.join("llama.exe"), "la nouvelle").unwrap();
            assert!(versions(&commun, "llama").is_empty());
            fs::create_dir(&cible).unwrap();
            fs::write(cible.join("llama.exe"), "la sienne").unwrap();
            Ok(())
        };
        let essayer = |_: &Path| -> Result<(), String> { panic!("rien à essayer") };
        let plage = Plage::majeure((1, 0, 0));
        let issue = mettre_a_jour(&commun, "Aria-MD", "llama", plage, (1, 3, 0), remplir, essayer);
        assert_eq!(issue, Ok(Issue::DejaLa(cible.clone())));
        assert_eq!(fs::read_to_string(cible.join("llama.exe")).unwrap(), "la sienne");
        let dossiers = fs::read_dir(dossier).unwrap().flatten();
        assert_eq!(dossiers.filter(|e| e.path().is_dir()).count(), 1);
    }
}

//! Désinstallation, par le bouton « Désinstaller » des Paramètres : retirer ce que l'appli a écrit hors de son
//! dossier de données (démarrage automatique, raccourci du Bureau s'il pointe vers elle), puis `programme\`. Les
//! données restent : les supprimer est un geste de l'utilisateur.
//!
//! Un exe qui tourne ne peut pas supprimer son propre fichier. Quand l'appli tourne depuis `programme\`, elle se
//! copie dans `cache\desinstallation\` et lance cette copie avec [`ARGUMENT_FINIR`] : la copie attend la fin de
//! l'appli, vide `programme\`, puis s'arrête. Elle ne peut pas se supprimer non plus : `cmd` retire son dossier une
//! fois qu'elle est arrêtée ([`copie_a_retirer`]) ; s'il n'y arrive pas, un lancement suivant le fait
//! ([`nettoyer_aide`]). La copie est l'exe seul : une appli qui livrerait des bibliothèques à côté de son exe devrait
//! les copier aussi.
//!
//! Ici, les règles qui se testent partout ; le registre est dans [`crate::demarrage`], la lecture du raccourci et
//! l'attente de la fin de l'appli dans l'exe.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use crate::Dossier;
use crate::installation::{self, LISTE, Place, SUFFIXE_ANCIEN, SUFFIXE_NOUVEAU};

/// Argument de la copie de l'exe qui finit la désinstallation, suivi du numéro du processus de l'appli à attendre.
pub const ARGUMENT_FINIR: &str = "--finir-desinstallation";

/// Le dossier du cache où l'exe se copie pour finir la désinstallation.
pub const DOSSIER_AIDE: &str = "desinstallation";

/// Pause entre deux essais de [`vider_programme_en_attendant`].
const PAUSE: Duration = Duration::from_millis(250);

/// Ce que la désinstallation fait de `programme\`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programme {
    /// Pas d'appli installée (mode portable) : rien à supprimer.
    Absent,
    /// Une appli est installée, mais l'exe en cours tourne ailleurs : `programme\` se supprime tout de suite.
    Maintenant,
    /// L'exe en cours vient de `programme\` : une copie de l'exe le supprime une fois l'appli fermée.
    ALaFermeture,
}

/// Ce que devient `programme\`, d'après l'endroit d'où tourne l'exe.
pub fn sort_de_programme(exe: &Path, programme: &Path) -> Programme {
    if !programme.is_dir() {
        return Programme::Absent;
    }
    match installation::place_de(exe, programme) {
        Place::Installee => Programme::ALaFermeture,
        Place::Ailleurs => Programme::Maintenant,
    }
}

/// Le raccourci pointe-t-il vers l'appli ? Sa cible est comparée, sans tenir compte de la casse, à l'exe installé et
/// à l'exe en cours : un raccourci vers autre chose n'est jamais retiré.
pub fn raccourci_a_nous(cible: &Path, exes: &[&Path]) -> bool {
    if cible.as_os_str().is_empty() {
        return false;
    }
    let normal = |p: &Path| {
        let complet = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        complet.to_string_lossy().to_lowercase()
    };
    let cible = normal(cible);
    exes.iter().any(|&exe| normal(exe) == cible)
}

/// Ce que [`vider_programme`] a fait.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bilan {
    /// Les fichiers de l'appli supprimés.
    pub supprimes: Vec<String>,
    /// Les fichiers de l'appli encore là : verrouillés, ou la liste, gardée tant qu'il en reste un.
    pub restants: Vec<String>,
    /// Ce que l'appli n'a pas installé (fichier ajouté à la main, dossier) : gardé.
    pub gardes: Vec<String>,
    /// `programme\` a été retiré.
    pub dossier_retire: bool,
    /// `programme\` est un lien ou une jonction : rien n'a été suivi ni supprimé.
    pub lien: bool,
}

impl Bilan {
    /// Le bilan en une ligne, pour le journal et l'interface ; une erreur si des fichiers de l'appli restent.
    ///
    /// # Errors
    /// Des fichiers de l'appli n'ont pas pu être supprimés : la ligne les nomme.
    pub fn resume(&self, programme: &Path) -> Result<String, String> {
        if !self.restants.is_empty() {
            return Err(format!(
                "pas entièrement supprimé, encore là : {} (dans {})",
                self.restants.join(", "),
                programme.display()
            ));
        }
        if self.lien {
            return Err(format!(
                "{} est un lien ou une jonction : rien n'a été supprimé",
                programme.display()
            ));
        }
        if self.gardes.is_empty() && !self.dossier_retire && programme.exists() {
            return Err(format!(
                "fichiers de l'appli supprimés, mais le dossier {} reste",
                programme.display()
            ));
        }
        if !self.gardes.is_empty() {
            return Ok(format!(
                "fichiers de l'appli supprimés ; gardé, car ajouté hors de l'appli : {} (dans {})",
                self.gardes.join(", "),
                programme.display()
            ));
        }
        if self.dossier_retire {
            return Ok(format!("{} supprimé", programme.display()));
        }
        Ok("rien à supprimer".to_owned())
    }
}

/// Les noms de fichiers que l'appli a installés : ceux de `fichiers.txt`, et la liste elle-même. Sans liste lisible,
/// l'exe de l'appli et la liste seulement.
fn noms_installes(programme: &Path) -> Vec<String> {
    let mut noms = installation::lire_liste(programme)
        .ok()
        .flatten()
        .unwrap_or_else(|| vec![installation::nom_exe()]);
    noms.push(LISTE.to_owned());
    noms
}

/// Le fichier vient-il de l'appli : un nom installé, ou le reste d'un remplacement (« .ancien », « .nouveau ») ?
fn est_a_nous(nom: &str, noms: &[String]) -> bool {
    let nom = nom.to_lowercase();
    let base = nom
        .strip_suffix(SUFFIXE_ANCIEN)
        .or_else(|| nom.strip_suffix(SUFFIXE_NOUVEAU))
        .unwrap_or(nom.as_str());
    let correspond = |n: &String| n.eq_ignore_ascii_case(&nom) || n.eq_ignore_ascii_case(base);
    noms.iter().any(correspond)
}

/// Supprime de `programme\` ce que l'appli y a installé, et rien d'autre : un fichier ajouté à la main ou un dossier
/// restent, et le bilan les nomme. `fichiers.txt` part en dernier, quand tout le reste est parti : tant qu'un
/// fichier est verrouillé, la liste dit encore ce qui est à l'appli. Le dossier n'est retiré que s'il est vide.
pub fn vider_programme(programme: &Path) -> Bilan {
    // `programme\` lui-même en lien ou en jonction (que Rust classe comme lien) : jamais suivi.
    let lien = fs::symlink_metadata(programme).is_ok_and(|m| m.file_type().is_symlink());
    if lien {
        return Bilan {
            lien,
            ..Bilan::default()
        };
    }
    let mut bilan = Bilan::default();
    let Ok(entrees) = fs::read_dir(programme) else {
        return bilan;
    };
    let noms = noms_installes(programme);
    let mut liste = None;
    for entree in entrees.flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        // Un lien ou un dossier n'est jamais suivi ni supprimé.
        let fichier = entree.file_type().is_ok_and(|t| t.is_file());
        if !fichier || !est_a_nous(&nom, &noms) {
            bilan.gardes.push(nom);
        } else if nom.eq_ignore_ascii_case(LISTE) {
            liste = Some((nom, entree.path()));
        } else if fs::remove_file(entree.path()).is_ok() {
            bilan.supprimes.push(nom);
        } else {
            bilan.restants.push(nom);
        }
    }
    if let Some((nom, chemin)) = liste {
        if bilan.restants.is_empty() && fs::remove_file(&chemin).is_ok() {
            bilan.supprimes.push(nom);
        } else {
            bilan.restants.push(nom);
        }
    }
    bilan.supprimes.sort();
    bilan.restants.sort();
    bilan.gardes.sort();
    let vide = bilan.restants.is_empty() && bilan.gardes.is_empty();
    bilan.dossier_retire = vide && fs::remove_dir(programme).is_ok();
    bilan
}

/// [`vider_programme`], repris tant qu'un fichier de l'appli reste verrouillé (l'exe qui vient de se fermer) ou que
/// le dossier, vide, ne se retire pas encore, au plus pendant `delai`.
pub fn vider_programme_en_attendant(programme: &Path, delai: Duration) -> Bilan {
    let fin = Instant::now() + delai;
    let mut supprimes = Vec::new();
    loop {
        let mut bilan = vider_programme(programme);
        supprimes.append(&mut bilan.supprimes);
        // Rien de plus à faire : il ne reste que ce que l'appli n'a pas installé.
        let seuls_gardes = bilan.restants.is_empty() && !bilan.gardes.is_empty();
        if !programme.exists() || bilan.lien || seuls_gardes || Instant::now() >= fin {
            supprimes.sort();
            bilan.supprimes = supprimes;
            return bilan;
        }
        thread::sleep(PAUSE);
    }
}

/// Le numéro du processus à attendre, si l'exe a été lancé pour finir une désinstallation.
pub fn processus_a_attendre<I, S>(arguments: I) -> Option<u32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut suite = arguments.into_iter();
    while let Some(argument) = suite.next() {
        if argument.as_ref().eq_ignore_ascii_case(ARGUMENT_FINIR) {
            return suite.next().and_then(|n| n.as_ref().parse().ok());
        }
    }
    None
}

/// Argument de la copie de fin : effacer aussi le dossier de données, une fois l'appli fermée.
pub const ARGUMENT_EFFACER: &str = "--effacer-donnees";

/// La copie de fin doit-elle effacer aussi les données ?
pub fn effacer_demande<I, S>(arguments: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    arguments
        .into_iter()
        .any(|a| a.as_ref().eq_ignore_ascii_case(ARGUMENT_EFFACER))
}

/// Le dossier de données peut-il être effacé en entier ? Seulement `<profil>\.Aria-<Nom>`, jamais le dossier commun
/// `.Aria` ni autre chose : une erreur de chemin ne doit rien emporter d'autre.
pub fn racine_effacable(racine: &Path, profil: &Path) -> bool {
    let Some(nom) = racine.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    racine.parent() == Some(profil)
        && nom.len() > ".Aria-".len()
        && nom.starts_with(".Aria-")
        && nom[".Aria-".len()..].bytes().all(|c| c.is_ascii_alphanumeric())
}

/// Les dossiers que l'appli garde quand l'utilisateur efface ses données (`Appli::garder_a_l_effacement`) sont-ils
/// acceptables ? Un nom seul, à la racine du dossier de données, sans `..` ni séparateur, ni point ou espace final ;
/// jamais `cache` (la copie de fin y tourne) ni `programme` (vidé par la désinstallation).
///
/// # Errors
/// Le premier nom refusé, avec la raison.
pub fn verifier_gardes(noms: &[&str]) -> Result<(), String> {
    for nom in noms {
        let refus = |raison: &str| Err(format!("garder à l'effacement « {nom} » : {raison}"));
        if nom.trim().is_empty() || *nom == "." || *nom == ".." || nom.contains(['\\', '/', ':']) {
            return refus("un nom seul est attendu, à la racine du dossier de données");
        }
        if nom.ends_with(['.', ' ']) {
            return refus("un nom ne finit ni par un point ni par une espace");
        }
        if ["cache", "programme"].iter().any(|r| r.eq_ignore_ascii_case(nom)) {
            return refus("le socle le vide à la désinstallation");
        }
    }
    Ok(())
}

/// Ce que l'appli dit ranger dans son dossier de données (`Appli::contenu_des_donnees`) se lit-il au milieu de la
/// phrase du dialogue ? Quelques mots sur une ligne, sans virgule ni point final : le dialogue fait l'énumération.
///
/// # Errors
/// Le premier texte refusé, avec la raison.
pub fn verifier_contenu(contenu: &[&str]) -> Result<(), String> {
    for texte in contenu {
        let refus = |raison: &str| Err(format!("contenu des données « {texte} » : {raison}"));
        if texte.is_empty() || texte.trim() != *texte {
            return refus("quelques mots sont attendus, sans espace autour");
        }
        if texte.contains(|c: char| c == ',' || c.is_control()) || texte.ends_with('.') {
            return refus("une seule chose par texte, sans virgule, retour à la ligne ni point final");
        }
    }
    Ok(())
}

/// Les dossiers qu'une appli calcule au moment d'effacer (`Appli::garder_selon`) : pour chacun, son nom à la racine du
/// dossier de données et ce qu'il contient. Une erreur dit pourquoi rien ne doit être effacé.
pub type GardeSelon = fn(&Dossier) -> Result<Vec<(String, String)>, String>;

static GARDE_SELON: OnceLock<GardeSelon> = OnceLock::new();

/// Retient le calcul de l'appli, une fois, au lancement.
pub fn definir_garde_selon(selon: GardeSelon) {
    let _ = GARDE_SELON.set(selon);
}

/// Ce que l'effacement des données doit garder, relu à chaque fois : les dossiers déclarés une fois pour toutes, puis
/// ceux que l'appli calcule.
///
/// # Errors
/// La raison pour laquelle rien ne doit être effacé : le refus de l'appli, ou un nom qu'elle donne et qui n'est pas
/// acceptable (voir [`verifier_gardes`]).
pub fn a_garder(dossier: &Dossier, fixes: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    reunir(dossier, fixes, GARDE_SELON.get().copied())
}

fn reunir(
    dossier: &Dossier,
    fixes: &[(&str, &str)],
    selon: Option<GardeSelon>,
) -> Result<Vec<(String, String)>, String> {
    let mut gardes: Vec<(String, String)> = fixes
        .iter()
        .map(|&(nom, pourquoi)| (nom.to_owned(), pourquoi.to_owned()))
        .collect();
    if let Some(selon) = selon {
        for (nom, pourquoi) in selon(dossier)? {
            if !gardes.iter().any(|(connu, _)| meme_nom(connu, &nom)) {
                gardes.push((nom, pourquoi));
            }
        }
    }
    let noms: Vec<&str> = gardes.iter().map(|(nom, _)| nom.as_str()).collect();
    verifier_gardes(&noms)?;
    Ok(gardes)
}

/// Ce que l'effacement laisserait en place s'il avait lieu maintenant : les dossiers de [`a_garder`] qui sont à la
/// racine du dossier de données, un lien dont la cible manque compris. L'interface nomme ceux-là, et le dossier de
/// données ne part en entier que s'il n'y en a aucun. S'il ne se lit pas, ils comptent tous : dans le doute, il reste.
///
/// # Errors
/// Celles de [`a_garder`] : rien ne doit être effacé.
pub fn gardes_en_place(dossier: &Dossier, fixes: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    let mut gardes = a_garder(dossier, fixes)?;
    let noms: io::Result<Vec<_>> = fs::read_dir(dossier.racine())
        .and_then(|entrees| entrees.map(|entree| entree.map(|e| e.file_name())).collect());
    if let Ok(noms) = noms {
        gardes.retain(|(garde, _)| noms.iter().any(|nom| est_garde(nom, garde)));
    }
    Ok(gardes)
}

/// L'entrée `nom` du dossier de données est-elle le dossier `garde` ?
fn est_garde(nom: &OsStr, garde: &str) -> bool {
    nom.to_str().is_some_and(|nom| meme_nom(nom, garde))
}

/// Deux noms que Windows tient pour le même dossier : la casse ne compte pas, accents compris.
fn meme_nom(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Efface tout le dossier de données, sauf la copie de fin (`cache\desinstallation\`), qui tourne encore, et les
/// dossiers `garder` que l'appli déclare. La copie part ensuite avec `cache\`, ou avec tout le dossier s'il n'y a rien
/// à garder (voir [`commande_effacement`]). Renvoie ce qui n'a pas pu l'être.
pub fn effacer_donnees_sauf_aide(racine: &Path, garder: &[&str]) -> Vec<String> {
    let aide = dossier_aide(&racine.join("cache"));
    let mut restes = Vec::new();
    let mut effacer = |chemin: &Path| {
        let resultat = if chemin.is_dir() && !chemin.is_symlink() {
            fs::remove_dir_all(chemin)
        } else {
            fs::remove_file(chemin)
        };
        if let Err(e) = resultat {
            restes.push(format!("{} : {e}", chemin.display()));
        }
    };
    for entree in fs::read_dir(racine).into_iter().flatten().flatten() {
        let chemin = entree.path();
        let nom = entree.file_name();
        if garder.iter().any(|garde| est_garde(&nom, garde)) {
            continue;
        }
        if chemin == racine.join("cache") {
            for sous in fs::read_dir(&chemin).into_iter().flatten().flatten() {
                if sous.path() != aide {
                    effacer(&sous.path());
                }
            }
        } else {
            effacer(&chemin);
        }
    }
    restes
}

/// Ce que l'utilisateur supprime lui-même quand la copie de fin n'a pas pu être lancée : `programme\` et, avec
/// `effacer`, le dossier de données. Ce que l'appli garde y est nommé, avec ce qu'il contient, et n'est jamais à
/// supprimer ; quand elle ne sait pas ce qu'elle garde, les données restent.
pub fn a_la_main(dossier: &Dossier, effacer: bool, fixes: &[(&str, &str)]) -> String {
    let supprime =
        |chemin: &Path| format!("Supprime {} à la main, une fois l'appli fermée", chemin.display());
    if !effacer {
        return format!("{}.", supprime(&dossier.programme()));
    }
    match gardes_en_place(dossier, fixes) {
        Ok(gardes) if gardes.is_empty() => format!("{}.", supprime(dossier.racine())),
        Ok(gardes) => {
            let gardes: Vec<String> = gardes
                .iter()
                .map(|(nom, pourquoi)| format!("{nom} ({pourquoi})"))
                .collect();
            format!(
                "Vide {} à la main, une fois l'appli fermée, sauf {}.",
                dossier.racine().display(),
                gardes.join(", ")
            )
        }
        Err(raison) => format!("{}, et rien d'autre : {raison}.", supprime(&dossier.programme())),
    }
}

/// La ligne de commande qui efface un dossier (les données, `cache\`, celui de la copie de fin) une fois la copie de
/// fin arrêtée : `cmd`, qui attend trois secondes puis supprime le dossier, et réessaie dix secondes plus tard s'il
/// reste. Un lien part sans que sa cible soit suivie. `None` si le chemin contient un caractère que `cmd`
/// interpréterait : rien n'est alors lancé, et le dossier reste.
pub fn commande_effacement(racine: &Path, ping: &Path) -> Option<String> {
    let chemin = racine.to_str()?;
    // `ping` par son chemin entier : cmd chercherait sinon d'abord dans le dossier d'où il est lancé. Sans
    // guillemets autour, qui changeraient la lecture de la ligne : un chemin avec une espace est refusé.
    let ping = ping.to_str()?;
    let special = |c| matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '%' | '!' | '\n' | '\r');
    if chemin.chars().any(special) || ping.chars().any(|c| special(c) || c == ' ') {
        return None;
    }
    // Deux essais : WebView2 peut tenir son cache quelques secondes après la fin de l'appli.
    Some(format!(
        "/d /c {ping} -n 4 127.0.0.1 >nul & rmdir /s /q \"{chemin}\" & if exist \"{chemin}\" \
         ({ping} -n 11 127.0.0.1 >nul & rmdir /s /q \"{chemin}\")"
    ))
}

/// Le dossier de la copie qui finit la désinstallation.
pub fn dossier_aide(cache: &Path) -> PathBuf {
    cache.join(DOSSIER_AIDE)
}

/// L'exe en cours est-il la copie rangée dans le cache ? Seule elle finit une désinstallation : un exe lancé
/// ailleurs avec [`ARGUMENT_FINIR`] ne supprime rien.
pub fn est_l_aide(exe: &Path, cache: &Path) -> bool {
    installation::place_de(exe, &dossier_aide(cache)) == Place::Installee
}

/// Le dossier que la copie de fin, `exe`, fait supprimer en partant quand les données restent : le sien, calculé
/// d'après le cache du dossier de données, jamais reçu d'un argument.
///
/// # Errors
/// Pourquoi il reste : `exe` n'est pas cette copie, ou il a les droits administrateur (`eleve`). Le cache est à
/// l'utilisateur : un programme sans droits y poserait un lien, et la suppression partirait ailleurs avec les droits.
pub fn copie_a_retirer(exe: &Path, cache: &Path, eleve: bool) -> Result<PathBuf, &'static str> {
    if !est_l_aide(exe, cache) {
        return Err("l'exe en cours n'est pas cette copie");
    }
    if eleve {
        return Err("elle tournait avec les droits administrateur");
    }
    Ok(dossier_aide(cache))
}

/// Copie l'exe dans `cache\desinstallation\` (contenu seul) et renvoie le chemin de la copie, à lancer avec
/// [`ARGUMENT_FINIR`].
///
/// # Errors
/// Une copie qui échoue.
pub fn preparer_aide(exe: &Path, cache: &Path) -> io::Result<PathBuf> {
    let dossier = dossier_aide(cache);
    fs::create_dir_all(&dossier)?;
    let copie = dossier.join(installation::nom_exe());
    installation::copier_contenu(exe, &copie)?;
    Ok(copie)
}

/// Retire la copie laissée par une désinstallation précédente ; encore utilisée, elle le sera au lancement suivant.
pub fn nettoyer_aide(cache: &Path) {
    let dossier = dossier_aide(cache);
    if dossier.is_dir() {
        // Encore verrouillée : le prochain lancement la retirera.
        let _ = fs::remove_dir_all(dossier);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation::{INFOS_BUILD, nom_exe};

    /// Un `programme\` installé : l'exe, BUILDINFO.txt et la liste.
    fn installer_dans(programme: &Path) {
        fs::create_dir_all(programme).unwrap();
        fs::write(programme.join(nom_exe()), "exe").unwrap();
        fs::write(programme.join(INFOS_BUILD), "infos").unwrap();
        let liste = [nom_exe(), INFOS_BUILD.to_owned()].join("\n");
        fs::write(programme.join(LISTE), liste).unwrap();
    }

    #[test]
    fn vider_supprime_les_fichiers_de_l_appli_et_le_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        installer_dans(&programme);
        let ancien = programme.join(format!("{}.ancien", nom_exe()));
        fs::write(&ancien, "vieil exe").unwrap();
        let bilan = vider_programme(&programme);
        assert!(bilan.restants.is_empty(), "{bilan:?}");
        assert!(bilan.gardes.is_empty(), "{bilan:?}");
        assert_eq!(bilan.supprimes.len(), 4, "{bilan:?}");
        assert!(bilan.dossier_retire);
        assert!(!programme.exists());
        assert!(bilan.resume(&programme).is_ok());
    }

    #[test]
    fn vider_garde_ce_que_l_appli_n_a_pas_installe() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        installer_dans(&programme);
        fs::write(programme.join("notes.txt"), "à moi").unwrap();
        let sous_dossier = programme.join("sous-dossier");
        fs::create_dir_all(&sous_dossier).unwrap();
        fs::write(sous_dossier.join(nom_exe()), "autre").unwrap();
        let bilan = vider_programme(&programme);
        let gardes = ["notes.txt", "sous-dossier"];
        assert_eq!(bilan.gardes, gardes);
        assert!(!bilan.dossier_retire);
        let notes = fs::read_to_string(programme.join("notes.txt")).unwrap();
        assert_eq!(notes, "à moi");
        assert!(sous_dossier.join(nom_exe()).is_file());
        assert!(!programme.join(nom_exe()).exists());
        let resume = bilan.resume(&programme).unwrap();
        assert!(resume.contains("notes.txt"), "{resume}");
    }

    #[test]
    fn vider_ne_touche_rien_hors_de_programme() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        installer_dans(&programme);
        // Une liste qui nommerait un fichier voisin est refusée : seuls l'exe de l'appli et la liste partent.
        fs::write(temp.path().join("voisin.txt"), "voisin").unwrap();
        let liste = format!("{}\n..\\voisin.txt\n", nom_exe());
        fs::write(programme.join(LISTE), liste).unwrap();
        let bilan = vider_programme(&programme);
        assert!(temp.path().join("voisin.txt").is_file());
        assert_eq!(bilan.gardes, [INFOS_BUILD]);
        assert!(!programme.join(nom_exe()).exists());
    }

    #[test]
    fn vider_un_dossier_absent_ne_fait_rien() {
        let temp = tempfile::tempdir().unwrap();
        let absent = temp.path().join("absent");
        let bilan = vider_programme(&absent);
        assert_eq!(bilan, Bilan::default());
        assert_eq!(bilan.resume(&absent).unwrap(), "rien à supprimer");
        let bilan = vider_programme_en_attendant(&absent, Duration::from_secs(5));
        assert_eq!(bilan, Bilan::default());
    }

    #[test]
    fn un_fichier_restant_est_une_erreur_qui_le_nomme() {
        let bilan = Bilan {
            restants: vec![nom_exe()],
            ..Bilan::default()
        };
        let erreur = bilan.resume(Path::new("programme")).unwrap_err();
        assert!(erreur.contains(&nom_exe()), "{erreur}");
    }

    #[test]
    fn un_dossier_qui_reste_est_une_erreur() {
        let temp = tempfile::tempdir().unwrap();
        let bilan = Bilan {
            supprimes: vec![nom_exe()],
            ..Bilan::default()
        };
        let erreur = bilan.resume(temp.path()).unwrap_err();
        assert!(erreur.contains("reste"), "{erreur}");
    }

    #[test]
    fn ce_que_devient_programme() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        let ailleurs = temp.path().join("zip").join(nom_exe());
        let sort = |exe: &Path| sort_de_programme(exe, &programme);
        assert_eq!(sort(&ailleurs), Programme::Absent);
        installer_dans(&programme);
        assert_eq!(sort(&ailleurs), Programme::Maintenant);
        assert_eq!(sort(&programme.join(nom_exe())), Programme::ALaFermeture);
    }

    #[test]
    fn seul_un_raccourci_vers_l_appli_est_a_nous() {
        let temp = tempfile::tempdir().unwrap();
        let programme = temp.path().join("programme");
        installer_dans(&programme);
        let installe = programme.join(nom_exe());
        let en_cours = temp.path().join("zip").join(nom_exe());
        let exes = [installe.as_path(), en_cours.as_path()];
        assert!(raccourci_a_nous(&installe, &exes));
        let autre_casse = PathBuf::from(installe.to_string_lossy().to_uppercase());
        assert!(raccourci_a_nous(&autre_casse, &exes));
        assert!(raccourci_a_nous(&en_cours, &exes));
        assert!(!raccourci_a_nous(&temp.path().join("autre.exe"), &exes));
        assert!(!raccourci_a_nous(Path::new(""), &exes));
    }

    #[test]
    fn le_processus_a_attendre_se_lit_dans_les_arguments() {
        let lire = |arguments: &[&str]| processus_a_attendre(arguments);
        assert_eq!(lire(&["--finir-desinstallation", "4242"]), Some(4242));
        assert_eq!(lire(&["x", "--FINIR-DESINSTALLATION", "7"]), Some(7));
        assert_eq!(lire(&["--finir-desinstallation"]), None);
        assert_eq!(lire(&["--finir-desinstallation", "abc"]), None);
        assert_eq!(lire(&["--silencieux"]), None);
    }

    #[test]
    fn l_aide_est_une_copie_dans_le_cache_retiree_ensuite() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("cache");
        let programme = temp.path().join("programme");
        fs::create_dir_all(&programme).unwrap();
        let exe = programme.join(nom_exe());
        fs::write(&exe, "exe").unwrap();
        assert!(!est_l_aide(&exe, &cache));
        let copie = preparer_aide(&exe, &cache).unwrap();
        assert_eq!(fs::read_to_string(&copie).unwrap(), "exe");
        assert!(est_l_aide(&copie, &cache));
        nettoyer_aide(&cache);
        assert!(!dossier_aide(&cache).exists());
        assert!(exe.is_file());
    }

    #[test]
    fn la_copie_de_fin_ne_fait_retirer_que_son_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("cache");
        let exe = temp.path().join(nom_exe());
        fs::write(&exe, "exe").unwrap();
        let copie = preparer_aide(&exe, &cache).unwrap();
        assert_eq!(
            copie_a_retirer(&copie, &cache, false),
            Ok(cache.join("desinstallation"))
        );
    }

    #[test]
    fn un_exe_qui_n_est_pas_la_copie_ne_fait_rien_retirer() {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("cache");
        for ailleurs in [
            temp.path().join("programme"),
            cache.clone(),
            cache.join("desinstallation").join("dedans"),
            temp.path().join("autre").join("cache").join("desinstallation"),
        ] {
            fs::create_dir_all(&ailleurs).unwrap();
            let exe = ailleurs.join(nom_exe());
            fs::write(&exe, "exe").unwrap();
            assert!(copie_a_retirer(&exe, &cache, false).is_err(), "{}", exe.display());
        }
    }

    #[test]
    fn seul_le_dossier_d_une_appli_s_efface() {
        let profil = Path::new("profil");
        assert!(racine_effacable(&profil.join(".Aria-Atlas"), profil));
        for refuse in [
            profil.join(".Aria"),
            profil.join(".Aria-"),
            profil.join("Documents"),
            profil.join(".Aria-At las"),
            profil.join("x").join(".Aria-Atlas"),
            PathBuf::from(".Aria-Atlas"),
        ] {
            assert!(!racine_effacable(&refuse, profil), "{}", refuse.display());
        }
    }

    #[test]
    fn l_effacement_garde_la_copie_de_fin() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(".Aria-Essai");
        let aide = dossier_aide(&racine.join("cache"));
        fs::create_dir_all(&aide).unwrap();
        fs::write(aide.join("Aria-Essai.exe"), "exe").unwrap();
        fs::create_dir_all(racine.join("cache").join("webview")).unwrap();
        fs::create_dir_all(racine.join("sauvegardes")).unwrap();
        fs::write(racine.join("reglages.json"), "{}").unwrap();
        fs::write(racine.join("sauvegardes").join("x.json"), "{}").unwrap();
        assert!(effacer_donnees_sauf_aide(&racine, &[]).is_empty());
        let restes: Vec<_> = fs::read_dir(&racine)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(restes, ["cache"]);
        assert!(aide.join("Aria-Essai.exe").is_file());
        assert!(!racine.join("cache").join("webview").exists());
    }

    #[test]
    fn l_effacement_garde_les_dossiers_declares_par_l_appli() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join(".Aria-Essai");
        let aide = dossier_aide(&racine.join("cache"));
        fs::create_dir_all(&aide).unwrap();
        fs::create_dir_all(racine.join("models").join("llama")).unwrap();
        fs::write(racine.join("models").join("llama").join("poids.gguf"), "26 Go").unwrap();
        fs::create_dir_all(racine.join("data")).unwrap();
        fs::write(racine.join("reglages.json"), "{}").unwrap();
        assert!(effacer_donnees_sauf_aide(&racine, &["Models"]).is_empty());
        let mut restes: Vec<_> = fs::read_dir(&racine)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        restes.sort();
        assert_eq!(restes, ["cache", "models"]);
        assert!(racine.join("models").join("llama").join("poids.gguf").is_file());
    }

    #[test]
    fn un_nom_garde_est_seul_et_hors_du_socle() {
        assert!(verifier_gardes(&["models", "code", "engines"]).is_ok());
        assert!(verifier_gardes(&[]).is_ok());
        for nom in ["", "..", r"a\b", "a/b", "C:x", "models.", "Cache", "programme"] {
            assert!(verifier_gardes(&[nom]).is_err(), "{nom:?} aurait dû être refusé");
        }
    }

    #[test]
    fn le_contenu_des_donnees_tient_dans_une_phrase() {
        assert!(verifier_contenu(&[]).is_ok());
        assert!(verifier_contenu(&["campagnes", "clés d'accès à tes sites"]).is_ok());
        for texte in [
            "",
            " ",
            " campagnes",
            "campagnes, personnages",
            "campagnes.",
            "campagnes\npersonnages",
        ] {
            assert!(
                verifier_contenu(&[texte]).is_err(),
                "{texte:?} aurait dû être refusé"
            );
        }
    }

    #[test]
    fn la_commande_d_effacement_refuse_les_caracteres_de_cmd() {
        let ping = Path::new(r"C:\Windows\System32\ping.exe");
        let commande = commande_effacement(Path::new(r"C:\Users\Jean Dupont\.Aria-Atlas"), ping).unwrap();
        assert!(
            commande.ends_with(r#"rmdir /s /q "C:\Users\Jean Dupont\.Aria-Atlas")"#),
            "{commande}"
        );
        assert!(
            commande.starts_with(r"/d /c C:\Windows\System32\ping.exe -n 4 127.0.0.1 >nul & rmdir"),
            "{commande}"
        );
        for chemin in [
            r"C:\Users\a&b\.Aria-X",
            r"C:\Users\a%b%\.Aria-X",
            r#"C:\Users\a"b\.Aria-X"#,
        ] {
            assert!(commande_effacement(Path::new(chemin), ping).is_none(), "{chemin}");
        }
        // Un `ping` au chemin que cmd couperait : refusé plutôt qu'exécuté de travers.
        let avec_espace = Path::new(r"C:\Mes outils\ping.exe");
        assert!(commande_effacement(Path::new(r"C:\x"), avec_espace).is_none());
    }

    #[test]
    fn l_argument_d_effacement_se_lit() {
        assert!(effacer_demande([
            "--finir-desinstallation",
            "12",
            "--effacer-donnees"
        ]));
        assert!(!effacer_demande(["--finir-desinstallation", "12"]));
    }

    #[test]
    fn les_dossiers_calcules_s_ajoutent_aux_dossiers_declares() {
        let temp = tempfile::tempdir().unwrap();
        let selon: GardeSelon = |_| {
            Ok(vec![
                ("Models".to_owned(), "en double".to_owned()),
                ("rendus".to_owned(), "les images".to_owned()),
            ])
        };
        let gardes = reunir(
            &Dossier::a(temp.path()),
            &[("models", "les modèles")],
            Some(selon),
        )
        .unwrap();
        let noms: Vec<&str> = gardes.iter().map(|(nom, _)| nom.as_str()).collect();
        assert_eq!(noms, ["models", "rendus"]);
    }

    #[test]
    fn un_refus_ou_un_nom_inacceptable_de_l_appli_empeche_tout_effacement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let refus: GardeSelon = |_| Err("des modèles sont mêlés aux données".to_owned());
        assert_eq!(
            reunir(&dossier, &[], Some(refus)),
            Err("des modèles sont mêlés aux données".to_owned())
        );
        let chemin: GardeSelon = |_| Ok(vec![("a\\b".to_owned(), "un chemin".to_owned())]);
        assert!(reunir(&dossier, &[], Some(chemin)).is_err());
    }

    const MODELES: (&str, &str) = ("models", "les modèles de la version 0.27, 26 Go");

    #[test]
    fn seuls_les_dossiers_gardes_qui_sont_la_comptent() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        fs::create_dir_all(dossier.racine().join("Models")).unwrap();
        let gardes = gardes_en_place(&dossier, &[MODELES, ("rendus", "les images")]).unwrap();
        assert_eq!(gardes, [(MODELES.0.to_owned(), MODELES.1.to_owned())]);
    }

    #[test]
    fn un_dossier_de_donnees_illisible_fait_compter_tous_les_dossiers_gardes() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        // Un fichier à sa place : son contenu ne se liste pas.
        fs::write(dossier.racine(), "un fichier").unwrap();
        assert_eq!(gardes_en_place(&dossier, &[MODELES]).unwrap().len(), 1);
    }

    /// Des modèles rangés sur un disque débranché : le lien reste à garder, même si sa cible manque.
    #[cfg(windows)]
    #[test]
    fn un_lien_dont_la_cible_manque_est_encore_a_garder() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        fs::create_dir_all(dossier.racine()).unwrap();
        let cible = temp.path().join("disque");
        fs::create_dir_all(&cible).unwrap();
        let lien = dossier.racine().join("models");
        let sortie = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&lien)
            .arg(&cible)
            .output()
            .unwrap();
        assert!(sortie.status.success(), "{sortie:?}");
        fs::remove_dir(&cible).unwrap();
        assert!(!lien.exists(), "la cible manque");
        assert_eq!(gardes_en_place(&dossier, &[MODELES]).unwrap().len(), 1);
        assert!(effacer_donnees_sauf_aide(dossier.racine(), &["models"]).is_empty());
        assert!(lien.is_symlink(), "l'effacement garde le même");
    }

    #[test]
    fn a_la_main_sans_rien_a_garder_le_programme_ou_tout_le_dossier() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        fs::create_dir_all(dossier.racine()).unwrap();
        assert_eq!(
            a_la_main(&dossier, false, &[MODELES]),
            format!(
                "Supprime {} à la main, une fois l'appli fermée.",
                dossier.programme().display()
            )
        );
        assert_eq!(
            a_la_main(&dossier, true, &[MODELES]),
            format!(
                "Supprime {} à la main, une fois l'appli fermée.",
                dossier.racine().display()
            ),
            "déclaré mais absent : il n'y a rien à garder"
        );
    }

    #[test]
    fn a_la_main_nomme_ce_qui_est_garde_au_lieu_du_dossier_entier() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        fs::create_dir_all(dossier.racine().join("models")).unwrap();
        assert_eq!(
            a_la_main(&dossier, true, &[MODELES]),
            format!(
                "Vide {} à la main, une fois l'appli fermée, sauf models (les modèles de la version 0.27, 26 Go).",
                dossier.racine().display()
            )
        );
    }

    #[test]
    fn a_la_main_laisse_les_donnees_quand_l_appli_ne_sait_pas_ce_qu_elle_garde() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Essai"));
        fs::create_dir_all(dossier.racine()).unwrap();
        let texte = a_la_main(&dossier, true, &[("a\\b", "un nom refusé")]);
        let programme = dossier.programme().display().to_string();
        assert!(
            texte.starts_with(&format!("Supprime {programme} à la main")),
            "{texte}"
        );
        assert!(texte.contains("un nom seul est attendu"), "{texte}");
    }

    #[test]
    fn un_dossier_garde_se_reconnait_quelle_que_soit_la_casse_des_accents() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path();
        fs::create_dir_all(racine.join("Écrits")).unwrap();
        fs::write(racine.join("autre.txt"), "x").unwrap();
        assert!(effacer_donnees_sauf_aide(racine, &["écrits"]).is_empty());
        assert!(racine.join("Écrits").is_dir());
        assert!(!racine.join("autre.txt").exists());
    }
}

//! `journal.json`, dans le dossier de données : les 500 dernières opérations, de la plus ancienne à la plus récente.
//! Jamais de secret dans un bilan.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;

use crate::{Dossier, donnees, verrou};

/// La forme d'une date du journal : `2026-11-21T19:05:00+01:00` (RFC 3339 à la seconde, décalage toujours chiffré,
/// `+00:00` en UTC).
const FORME_DATE: &[BorrowedFormatItem<'static>] = format_description!(
    "[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory]:[offset_minute]"
);

/// Le nom sous lequel un journal illisible (abîmé, ou d'une ancienne version dans un autre format) est mis de côté avant
/// que le journal reparte de zéro. Le premier gardé n'est jamais remplacé : c'est celui de l'ancienne version.
const ILLISIBLE: &str = "journal.illisible.json";

/// Le plus d'opérations gardées.
pub const OPERATIONS_MAX: usize = 500;

/// Une opération du journal : quand, quoi, et son bilan en une ligne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    /// Date et heure locales, avec leur décalage (`2026-11-21T19:05:00+01:00`).
    pub date: String,
    /// Le genre d'opération : « lancement », « réglages », « sauvegarde »…
    #[serde(rename = "type")]
    pub genre: String,
    /// Ce qui s'est passé, en une ligne.
    pub bilan: String,
    /// Les champs que cette version ne connaît pas (une ancienne version de l'appli en écrivait d'autres, comme un
    /// lien vers un rapport) : ils sont gardés tels quels à chaque réécriture du journal.
    #[serde(flatten)]
    pub autres: serde_json::Map<String, serde_json::Value>,
}

/// Deux écritures du journal en même temps n'en perdent aucune. Vaut entre les fils de ce processus ; entre deux
/// processus, c'est le tour que prend [`ajouter`].
static VERROU: Mutex<()> = Mutex::new(());

/// L'attente la plus longue quand un autre processus de l'appli écrit : une ligne lui prend quelques millisecondes.
const ATTENTE: Duration = Duration::from_secs(1);

/// Les journaux d'une ancienne version que l'appli convertit elle-même (`Appli::avant_ecriture`), tant qu'elle ne l'a
/// pas fait. Par chemin : chaque test a le sien.
static A_CONVERTIR: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// L'appli convertit elle-même le journal de ce dossier. D'ici là ([`conversion_faite`]), un journal que le socle ne
/// sait pas lire reste en place, et ce qui devait s'y ajouter est perdu.
#[cfg(feature = "fenetre")]
pub(crate) fn attendre_la_conversion(dossier: &Dossier) {
    let mut attendus = A_CONVERTIR.lock().unwrap_or_else(PoisonError::into_inner);
    attendus.push(dossier.journal());
}

/// L'appli a converti le journal de ce dossier : le socle y écrit comme d'habitude.
#[cfg(feature = "fenetre")]
pub(crate) fn conversion_faite(dossier: &Dossier) {
    let journal = dossier.journal();
    let mut attendus = A_CONVERTIR.lock().unwrap_or_else(PoisonError::into_inner);
    attendus.retain(|attendu| *attendu != journal);
}

fn attend_sa_conversion(journal: &Path) -> bool {
    let attendus = A_CONVERTIR.lock().unwrap_or_else(PoisonError::into_inner);
    attendus.iter().any(|attendu| attendu == journal)
}

/// Ajoute une opération au journal. Ne renvoie pas d'erreur : un journal qui ne s'écrit pas ne doit pas faire
/// échouer l'opération elle-même.
///
/// Le diagnostic recopie les dernières lignes, et se colle dans un signalement public : un bilan ne nomme ni un secret,
/// ni un fichier choisi par l'utilisateur (décision 0022).
pub fn consigner(dossier: &Dossier, genre: &str, bilan: &str) {
    consigner_a(dossier, genre, bilan, crate::maintenant());
}

/// [`consigner`], à une date donnée (tests).
pub fn consigner_a(dossier: &Dossier, genre: &str, bilan: &str, quand: OffsetDateTime) {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    ajouter(dossier, genre, bilan, quand);
}

/// [`consigner`], sans attendre ce processus : rien si le journal y est déjà en cours d'écriture. Pour le crochet de
/// panique (`plantage`), qui peut partir au milieu d'une écriture du journal, sur le même fil : attendre le verrou le
/// bloquerait pour toujours. Un autre processus, lui, s'attend au plus [`ATTENTE`]. Rend `true` si l'opération est
/// écrite (ou du moins tentée).
pub(crate) fn consigner_si_libre(dossier: &Dossier, genre: &str, bilan: &str) -> bool {
    ecrire_si_libre(&VERROU, dossier, genre, bilan)
}

/// [`consigner_si_libre`], avec un verrou donné : un test y met le sien, que les autres tests ne prennent jamais.
pub(crate) fn ecrire_si_libre(verrou: &Mutex<()>, dossier: &Dossier, genre: &str, bilan: &str) -> bool {
    let _verrou = match verrou.try_lock() {
        Ok(verrou) => verrou,
        // Un fil a paniqué en écrivant : le journal reste lisible, on écrit quand même.
        Err(std::sync::TryLockError::Poisoned(empoisonne)) => empoisonne.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return false,
    };
    ajouter(dossier, genre, bilan, crate::maintenant());
    true
}

/// Ajoute une opération au journal ; le verrou est déjà pris.
fn ajouter(dossier: &Dossier, genre: &str, bilan: &str, quand: OffsetDateTime) {
    ajouter_en_attendant(dossier, genre, bilan, quand, ATTENTE);
}

/// [`ajouter`], avec l'attente la plus longue donnée : un test en prend une que même un poste très lent n'atteint pas.
fn ajouter_en_attendant(
    dossier: &Dossier,
    genre: &str,
    bilan: &str,
    quand: OffsetDateTime,
    attente: Duration,
) {
    let journal = dossier.journal();
    // L'appli doit encore convertir ce journal : tant qu'il n'est pas au format du socle, rien ne s'y écrit, et il ne va
    // pas de côté.
    if attend_sa_conversion(&journal) && !au_format(&journal) {
        return;
    }
    // L'ancienne et la nouvelle version de l'appli se croisent pendant une relance : sans ce tour, de la lecture à
    // l'écriture, l'une efface la ligne de l'autre. Pas rendu à temps, la ligne s'écrit quand même, au risque d'en
    // effacer une autre : mieux vaut cela qu'une appli figée.
    let _tour = verrou::prendre(&verrou::nom("journal", dossier.racine()), attente);
    // Un journal qui existe mais ne se lit pas n'est pas réécrit : cette ligne se perd, pas les autres.
    let Ok(mut operations) = donnees::lire_registre::<Vec<Operation>>(&journal, Some(ILLISIBLE)) else {
        return;
    };
    operations.push(Operation {
        // La forme ne demande que des champs qu'une date a toujours : le formatage ne peut pas échouer.
        date: quand.format(FORME_DATE).unwrap_or_default(),
        genre: genre.to_owned(),
        bilan: bilan.to_owned(),
        autres: serde_json::Map::new(),
    });
    if operations.len() > OPERATIONS_MAX {
        operations.drain(..operations.len() - OPERATIONS_MAX);
    }
    if let Ok(texte) = serde_json::to_string_pretty(&operations) {
        // Dossier en lecture seule, fichier verrouillé : l'opération a eu lieu quand même.
        let _ = donnees::ecrire_entier(&dossier.journal(), texte.as_bytes());
    }
}

/// Une ligne peut-elle s'ajouter sans rien perdre ? Oui si le journal n'existe pas, ou s'il se lit au format du socle.
fn au_format(journal: &Path) -> bool {
    match fs::read(journal) {
        Ok(octets) => serde_json::from_slice::<Vec<Operation>>(&octets).is_ok(),
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// Opérations enregistrées, de la plus ancienne à la plus récente ; aucune si le fichier est absent ou illisible.
pub fn lire(dossier: &Dossier) -> Vec<Operation> {
    donnees::lire_registre(&dossier.journal(), None).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn un_journal_en_cours_d_ecriture_n_est_pas_attendu_par_le_crochet_de_panique() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let verrou = Mutex::new(());
        // Avec le verrou déjà pris (une écriture en cours), rien n'attend et rien n'est écrit.
        let pris = verrou.lock().unwrap();
        assert!(!ecrire_si_libre(&verrou, &dossier, "plantage", "pris"));
        drop(pris);
        assert!(lire(&dossier).is_empty());
        assert!(ecrire_si_libre(&verrou, &dossier, "plantage", "libre"));
        assert_eq!(lire(&dossier).len(), 1);
    }

    #[test]
    fn un_fil_mort_en_ecrivant_n_empeche_pas_le_crochet_de_panique_d_ecrire() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        dossier.preparer().unwrap();
        let verrou = Mutex::new(());
        std::thread::scope(|portee| {
            let mort = portee.spawn(|| {
                let _pris = verrou.lock().unwrap();
                panic!("panique voulue par le test");
            });
            assert!(mort.join().is_err());
        });
        assert!(verrou.is_poisoned());
        assert!(ecrire_si_libre(
            &verrou,
            &dossier,
            "plantage",
            "après une panique"
        ));
        assert_eq!(lire(&dossier).len(), 1);
    }

    #[test]
    fn consigner_ajoute_a_la_fin() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        consigner(&dossier, "lancement", "premier");
        consigner(&dossier, "réglages", "second");
        let ops = lire(&dossier);
        assert_eq!(ops.len(), 2);
        assert_eq!(
            (ops[0].genre.as_str(), ops[1].bilan.as_str()),
            ("lancement", "second")
        );
    }

    #[test]
    fn le_journal_garde_les_500_dernieres() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for n in 0..OPERATIONS_MAX + 3 {
            consigner(&dossier, "essai", &n.to_string());
        }
        let ops = lire(&dossier);
        assert_eq!(ops.len(), OPERATIONS_MAX);
        assert_eq!(ops[0].bilan, "3");
    }

    #[test]
    fn un_journal_illisible_repart_de_zero() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::write(dossier.journal(), "{ abîmé").unwrap();
        assert!(lire(&dossier).is_empty());
        consigner(&dossier, "essai", "repart");
        assert_eq!(lire(&dossier).len(), 1);
        let cote = temp.path().join(ILLISIBLE);
        assert_eq!(fs::read_to_string(&cote).unwrap(), "{ abîmé");
    }

    #[test]
    fn le_journal_d_une_ancienne_version_est_garde_une_seule_fois() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let ancien = r#"{"format":"v2","lignes":[]}"#;
        fs::write(dossier.journal(), ancien).unwrap();
        consigner(&dossier, "essai", "premier");
        fs::write(dossier.journal(), "abîmé ensuite").unwrap();
        consigner(&dossier, "essai", "second");
        assert_eq!(fs::read_to_string(temp.path().join(ILLISIBLE)).unwrap(), ancien);
    }

    #[cfg(windows)]
    #[test]
    fn un_journal_tenu_par_un_autre_programme_n_est_pas_reecrit() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        consigner(&dossier, "essai", "premier");
        consigner(&dossier, "essai", "second");
        let tenu = donnees::tenir(&dossier.journal()).unwrap();
        consigner(&dossier, "essai", "perdu");
        drop(tenu);
        let bilans: Vec<String> = lire(&dossier).into_iter().map(|o| o.bilan).collect();
        assert_eq!(bilans, ["premier", "second"]);
    }

    /// L'ancienne et la nouvelle version de l'appli se croisent pendant une relance : ce test se relance lui-même dans
    /// d'autres processus, qui écrivent tous dans le même journal.
    #[cfg(windows)]
    #[test]
    fn des_processus_qui_ecrivent_en_meme_temps_ne_perdent_aucune_ligne() {
        const RELANCE: &str = "ARIA_ESSAI_JOURNAL_PARTAGE";
        const PROCESSUS: usize = 3;
        const LIGNES: usize = 40;
        // Avec [`ATTENTE`], une machine assez lente dépasse la limite : la ligne s'écrit alors sans son tour, comme prévu,
        // et peut en effacer une autre. Ce test juge le tour, pas la vitesse de la machine.
        const LARGE: Duration = Duration::from_secs(120);
        if let Some(racine) = std::env::var_os(RELANCE) {
            let dossier = Dossier::a(racine);
            for n in 0..LIGNES {
                let bilan = format!("{} {n}", std::process::id());
                ajouter_en_attendant(&dossier, "essai", &bilan, crate::maintenant(), LARGE);
            }
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let moi = std::env::current_exe().unwrap();
        let nom = "journal::tests::des_processus_qui_ecrivent_en_meme_temps_ne_perdent_aucune_ligne";
        let enfants: Vec<_> = (0..PROCESSUS)
            .map(|_| {
                std::process::Command::new(&moi)
                    .args(["--exact", nom])
                    .env(RELANCE, temp.path())
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut enfant in enfants {
            assert!(enfant.wait().unwrap().success());
        }
        assert_eq!(lire(&Dossier::a(temp.path())).len(), PROCESSUS * LIGNES);
    }

    #[cfg(windows)]
    #[test]
    fn un_tour_jamais_rendu_retarde_la_ligne_sans_la_perdre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        // Un autre programme garde le verrou : ce fil le tient, l'écriture part d'un autre.
        let garde = verrou::prendre(&verrou::nom("journal", dossier.racine()), ATTENTE).unwrap();
        let debut = std::time::Instant::now();
        std::thread::scope(|fils| {
            fils.spawn(|| consigner(&dossier, "essai", "quand même"))
                .join()
                .unwrap();
        });
        assert!(debut.elapsed() >= ATTENTE);
        drop(garde);
        assert_eq!(lire(&dossier).len(), 1);
    }

    #[test]
    fn les_champs_d_un_ancien_journal_survivent_a_la_reecriture() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let ancien = r#"[{"date":"2026-11-21T19:05:00+01:00","type":"analyse","bilan":"fait","rapport":"rapport-1.md"}]"#;
        fs::write(dossier.journal(), ancien).unwrap();
        consigner(&dossier, "essai", "nouvelle ligne");
        let brut: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dossier.journal()).unwrap()).unwrap();
        assert_eq!(brut[0]["rapport"], "rapport-1.md");
        assert_eq!(brut[1]["bilan"], "nouvelle ligne");
        assert!(brut[1].get("rapport").is_none());
        // Un journal d'une ancienne version qui se lit n'est pas mis de côté comme illisible.
        assert!(!temp.path().join(ILLISIBLE).exists());
    }

    #[test]
    fn la_date_porte_son_decalage() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        consigner(&dossier, "essai", "date");
        let date = &lire(&dossier)[0].date;
        let rfc3339 = time::format_description::well_known::Rfc3339;
        assert!(OffsetDateTime::parse(date, &rfc3339).is_ok(), "{date}");
    }

    #[test]
    fn la_date_est_a_la_seconde_avec_un_decalage_chiffre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let quand = time::macros::datetime!(2026-11-21 19:05:00.123 +1);
        consigner_a(&dossier, "essai", "heure locale", quand);
        consigner_a(&dossier, "essai", "UTC", quand.to_offset(time::UtcOffset::UTC));
        let ops = lire(&dossier);
        assert_eq!(ops[0].date, "2026-11-21T19:05:00+01:00");
        assert_eq!(ops[1].date, "2026-11-21T18:05:00+00:00");
    }

    #[test]
    fn un_dossier_impossible_ne_fait_pas_echouer() {
        let temp = tempfile::tempdir().unwrap();
        let fichier = temp.path().join("pas-un-dossier");
        fs::write(&fichier, "x").unwrap();
        consigner(&Dossier::a(fichier.join("dessous")), "essai", "rien");
    }
}

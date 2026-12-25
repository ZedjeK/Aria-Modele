//! Les programmes que l'appli lance et qui doivent s'arrêter avec elle : un moteur local, un serveur. Sous Windows, un
//! programme survit à celui qui l'a lancé : la fenêtre fermée, un plantage ou un arrêt par le Gestionnaire des tâches le
//! laisseraient tourner seul, avec sa mémoire et son port.
//!
//! Un programme attaché entre dans un « job » de Windows dont l'appli tient la seule poignée. Windows la ferme à la fin
//! de l'appli, quelle qu'en soit la façon, et arrête alors tout ce que le job contient.
//!
//! Rien n'est attaché d'office : la nouvelle version lancée par une mise à jour, la copie qui finit une désinstallation
//! et l'Explorateur doivent, eux, survivre à l'appli.

use std::process::Child;

/// Attache `enfant` à la vie de l'appli : il s'arrête avec elle, même après un plantage ou un arrêt forcé. Appelle-la
/// juste après `spawn` : les programmes que l'enfant lance ensuite sont attachés avec lui, pas ceux d'avant.
///
/// L'arrêt est net, sans prévenir l'enfant. Un programme qui doit ranger avant de finir se ferme d'abord dans
/// `Appli::avant_de_quitter`.
///
/// # Errors
/// Windows refuse d'attacher l'enfant, par exemple parce qu'il est déjà fini. L'enfant n'est pas arrêté pour autant :
/// c'est à l'appli de choisir entre le garder et l'arrêter.
#[cfg(windows)]
pub fn attacher(enfant: &Child) -> Result<(), String> {
    windows::job_de_l_appli()
        .and_then(|job| job.attacher(enfant))
        .map_err(|e| format!("Windows n'a pas pu lier ce programme à la vie de l'appli : {e}"))
}

/// Hors de Windows, rien à attacher : l'appli ne vise que Windows, le reste ne sert qu'aux tests.
///
/// # Errors
/// Jamais.
#[cfg(not(windows))]
pub fn attacher(_enfant: &Child) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::process::Child;
    use std::sync::OnceLock;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::core::{PCWSTR, Result};

    /// Un job qui arrête ses programmes quand sa poignée se ferme.
    pub struct Job(OwnedHandle);

    /// Le job de l'appli, créé au premier programme attaché. Il n'est jamais lâché : c'est la fin de l'appli qui ferme
    /// sa poignée. Un échec n'est pas gardé, l'appel suivant réessaie.
    pub fn job_de_l_appli() -> Result<&'static Job> {
        static JOB: OnceLock<Job> = OnceLock::new();
        if let Some(job) = JOB.get() {
            return Ok(job);
        }
        let neuf = Job::nouveau()?;
        // Un autre fil a pu passer entre-temps : son job sert, le nôtre se ferme, encore vide.
        Ok(JOB.get_or_init(|| neuf))
    }

    impl Job {
        #[allow(unsafe_code)]
        fn nouveau() -> Result<Self> {
            // Sans attributs de sécurité, la poignée ne s'hérite pas : un enfant qui la tiendrait garderait le job
            // ouvert après l'appli.
            // SAFETY : aucun pointeur n'est donné ; la poignée rendue est neuve.
            let brute = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
            // SAFETY : la poignée vient d'être créée : elle est valide et n'a pas d'autre propriétaire.
            let job = Self(unsafe { OwnedHandle::from_raw_handle(brute.0) });
            let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let taille = u32::try_from(std::mem::size_of_val(&limites)).unwrap_or(0);
            // SAFETY : `limites` vit pendant tout l'appel, et `taille` est la sienne ; la poignée est tenue par `job`.
            unsafe {
                SetInformationJobObject(
                    HANDLE(job.0.as_raw_handle()),
                    JobObjectExtendedLimitInformation,
                    (&raw const limites).cast(),
                    taille,
                )
            }?;
            Ok(job)
        }

        #[allow(unsafe_code)]
        pub fn attacher(&self, enfant: &Child) -> Result<()> {
            // SAFETY : les deux poignées sont tenues par `self` et `enfant`, qui vivent pendant tout l'appel.
            unsafe {
                AssignProcessToJobObject(HANDLE(self.0.as_raw_handle()), HANDLE(enfant.as_raw_handle()))
            }
        }
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};
    use std::{fs, thread};

    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
    };

    use super::attacher;

    /// Un programme de Windows qui dure bien plus que le test, et finit seul si le test échoue.
    fn long() -> Child {
        let systeme = std::env::var("SystemRoot").unwrap();
        Command::new(format!(r"{systeme}\System32\ping.exe"))
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Un processus suivi par sa poignée, prise pendant qu'il tourne : son numéro ne peut pas passer à un autre.
    struct Suivi(OwnedHandle);

    impl Suivi {
        #[allow(unsafe_code)]
        fn de(numero: u32) -> Self {
            // SAFETY : aucun pointeur n'est donné ; la poignée rendue est neuve.
            let brute =
                unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, numero) }.unwrap();
            // SAFETY : la poignée vient d'être ouverte : elle est valide et n'a pas d'autre propriétaire.
            Self(unsafe { OwnedHandle::from_raw_handle(brute.0) })
        }

        #[allow(unsafe_code)]
        fn fini_en(&self, delai: Duration) -> bool {
            let millisecondes = u32::try_from(delai.as_millis()).unwrap();
            // SAFETY : la poignée est tenue par `self` pendant tout l'appel.
            let etat = unsafe { WaitForSingleObject(HANDLE(self.0.as_raw_handle()), millisecondes) };
            etat == WAIT_OBJECT_0
        }

        #[allow(unsafe_code)]
        fn arreter(&self) {
            // SAFETY : la poignée est tenue par `self`, ouverte avec le droit d'arrêter.
            let _ = unsafe { TerminateProcess(HANDLE(self.0.as_raw_handle()), 1) };
        }
    }

    /// Le test se relance lui-même, dans un dossier où il se reconnaît comme l'appli : elle lance deux programmes, en
    /// attache un, dit leurs numéros, puis son père l'arrête de force, comme le Gestionnaire des tâches.
    #[test]
    fn un_programme_attache_s_arrete_avec_l_appli_arretee_de_force_et_lui_seul() {
        const MOI: &str =
            "enfants::tests::un_programme_attache_s_arrete_avec_l_appli_arretee_de_force_et_lui_seul";
        let de_l_appli = Path::new("dossier-de-l-appli-d-essai");
        if de_l_appli.is_dir() {
            let (attache, libre) = (long(), long());
            attacher(&attache).unwrap();
            let provisoire = de_l_appli.join("numeros.tmp");
            fs::write(&provisoire, format!("{} {}", attache.id(), libre.id())).unwrap();
            fs::rename(provisoire, de_l_appli.join("numeros.txt")).unwrap();
            thread::sleep(Duration::from_secs(60));
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join(de_l_appli);
        fs::create_dir(&dossier).unwrap();
        let mut appli = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", MOI])
            .current_dir(temp.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let limite = Instant::now() + Duration::from_secs(20);
        let mut numeros = String::new();
        while numeros.is_empty() && Instant::now() < limite {
            thread::sleep(Duration::from_millis(20));
            numeros = fs::read_to_string(dossier.join("numeros.txt")).unwrap_or_default();
        }
        let suivis: Vec<Suivi> = numeros
            .split(' ')
            .filter_map(|n| n.parse().ok())
            .map(Suivi::de)
            .collect();
        let [attache, libre] = suivis.as_slice() else {
            appli.kill().unwrap();
            panic!("l'appli d'essai n'a pas dit ses numéros : « {numeros} »");
        };
        let tournait = !attache.fini_en(Duration::from_millis(200));
        appli.kill().unwrap();
        appli.wait().unwrap();
        let arrete = attache.fini_en(Duration::from_secs(10));
        let survit = !libre.fini_en(Duration::from_millis(200));
        attache.arreter();
        libre.arreter();
        assert!(tournait, "attacher ne doit pas arrêter le programme");
        assert!(arrete, "le programme attaché tourne encore après l'appli");
        assert!(survit, "un programme pas attaché ne doit pas être arrêté");
    }

    #[test]
    fn un_programme_deja_fini_est_une_erreur_dite_en_francais() {
        let mut enfant = long();
        enfant.kill().unwrap();
        enfant.wait().unwrap();
        let erreur = attacher(&enfant).unwrap_err();
        assert!(
            erreur.starts_with("Windows n'a pas pu lier ce programme"),
            "{erreur}"
        );
    }
}

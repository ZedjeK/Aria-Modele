//! Le client HTTPS des applis Aria (fonction `http`, que `fenetre` et `telechargement` activent) : HTTPS seulement,
//! TLS de Windows (SChannel), certificats et proxy de Windows. Toute requête d'une appli vers Internet part d'un
//! client construit ici, celles du socle comprises (mises à jour, téléchargement vérifié).
//!
//! Pourquoi un seul endroit : `ureq` est compilé avec `native-tls` seul, mais son fournisseur TLS par défaut est
//! `rustls`. Un client construit sans `TlsProvider::NativeTls` panique à sa première requête HTTPS, et l'appli
//! s'arrête (Aria Vault 0.9.0 se fermait ainsi à la demande d'un certificat). La règle clippy de la stack
//! (`disallowed-methods`) refuse donc de construire un client `ureq` dans l'appli.
//!
//! ```ignore
//! use std::time::Duration;
//! use aria_coeur::http;
//!
//! let reponse = http::client(Duration::from_secs(30)).get("https://api.exemple.fr/etat").call();
//! ```
//!
//! Un service de ce PC, en HTTP sur `127.0.0.1` (un moteur local), part de [`configuration_locale`].

use std::time::Duration;

use ureq::Agent;
use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::typestate::AgentScope;

use crate::identite;

/// `ureq` lui-même, à la version du socle : ses types (`Agent`, `Error`, `http`…) pour l'appli, qui n'ajoute pas sa
/// propre dépendance à `ureq`.
pub use ureq;

/// La configuration de départ d'un client : HTTPS seulement, TLS et certificats de Windows, proxy de Windows,
/// `User-Agent` « Aria-Nom/version ». L'appli y ajoute ce qui lui est propre (délais, en-têtes) puis
/// `.build().into()` ; elle ne retire jamais le choix du TLS.
// Le seul endroit qui construit un client `ureq` : la règle `disallowed-methods` de clippy.toml le refuse partout
// ailleurs, justement pour que le choix du TLS de Windows ne soit jamais oublié.
#[allow(clippy::disallowed_methods)]
pub fn configuration() -> ConfigBuilder<AgentScope> {
    Agent::config_builder()
        .https_only(true)
        .user_agent(format!("{}/{}", identite::nom_exe(), identite::version()))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
}

/// La configuration de départ pour un service de ce PC, en HTTP sur la boucle locale (un moteur local sur `127.0.0.1`) :
/// celle de [`configuration`], HTTPS levé, sans proxy et sans suivre de redirection. Le proxy de Windows ne sert qu'à
/// sortir du PC : une demande à la boucle locale va droit au service, avec ce qu'elle porte.
pub fn configuration_locale() -> ConfigBuilder<AgentScope> {
    en_direct(configuration())
}

/// Ce que change un service de la boucle locale, sur la configuration donnée.
fn en_direct(configuration: ConfigBuilder<AgentScope>) -> ConfigBuilder<AgentScope> {
    configuration.https_only(false).proxy(None).max_redirects(0)
}

/// Un client prêt à servir, dont chaque requête est bornée à `delai`, de la connexion à la fin de la réponse.
pub fn client(delai: Duration) -> Agent {
    configuration().timeout_global(Some(delai)).build().into()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread::{self, JoinHandle};

    use super::*;

    /// Un port de la boucle locale, sans personne qui réponde.
    fn ecouter() -> (TcpListener, u16) {
        let ecouteur = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = ecouteur.local_addr().unwrap().port();
        (ecouteur, port)
    }

    /// Répond une fois à qui vient, et rend la première ligne de sa demande.
    fn repondre_une_fois(ecouteur: TcpListener, reponse: String) -> JoinHandle<String> {
        thread::spawn(move || {
            let (mut flux, _) = ecouteur.accept().unwrap();
            let mut lignes = BufReader::new(flux.try_clone().unwrap())
                .lines()
                .map(Result::unwrap);
            let premiere = lignes.next().unwrap_or_default();
            // La fin des en-têtes : une ligne vide.
            while lignes.next().is_some_and(|ligne| !ligne.is_empty()) {}
            flux.write_all(reponse.as_bytes()).unwrap();
            premiere
        })
    }

    /// Personne ne s'est présenté à ce port.
    fn personne(ecouteur: &TcpListener) -> bool {
        ecouteur.set_nonblocking(true).unwrap();
        ecouteur.accept().is_err()
    }

    #[test]
    fn un_service_local_est_appele_sans_passer_par_le_proxy() {
        let (proxy, port_proxy) = ecouter();
        let (service, port) = ecouter();
        let servi = repondre_une_fois(
            service,
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_owned(),
        );
        // Un poste réglé avec un proxy : celui de Windows, ou celui des variables d'environnement.
        let poste = configuration().proxy(Some(
            ureq::Proxy::new(&format!("http://127.0.0.1:{port_proxy}")).unwrap(),
        ));
        let agent: Agent = en_direct(poste)
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .into();
        let reponse = agent.get(format!("http://127.0.0.1:{port}/v1/models")).call();
        assert_eq!(reponse.unwrap().body_mut().read_to_string().unwrap(), "ok");
        assert_eq!(servi.join().unwrap(), "GET /v1/models HTTP/1.1");
        assert!(personne(&proxy));
    }

    #[test]
    fn un_service_local_ne_renvoie_pas_la_demande_ailleurs() {
        let (ailleurs, port_ailleurs) = ecouter();
        let (service, port) = ecouter();
        let servi = repondre_une_fois(
            service,
            format!(
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port_ailleurs}/\r\nContent-Length: 0\r\n\r\n"
            ),
        );
        let agent: Agent = configuration_locale()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .into();
        let reponse = agent.get(format!("http://127.0.0.1:{port}/")).call();
        assert_eq!(reponse.unwrap().status(), 302);
        servi.join().unwrap();
        assert!(personne(&ailleurs));
    }

    #[test]
    fn une_requete_https_rend_une_erreur_et_ne_panique_pas() {
        // Un serveur qui accepte puis ferme, sans TLS. Sans le choix de `NativeTls`, `ureq` paniquerait ici
        // (« provider is Rustls but feature is not enabled ») au lieu de rendre une erreur.
        let ecouteur = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = ecouteur.local_addr().unwrap().port();
        let serveur = thread::spawn(move || drop(ecouteur.accept()));
        let resultat = client(Duration::from_secs(10))
            .get(format!("https://127.0.0.1:{port}/"))
            .call();
        assert!(resultat.is_err());
        serveur.join().unwrap();
    }

    #[test]
    fn une_adresse_http_est_refusee() {
        let erreur = client(Duration::from_secs(5))
            .get("http://127.0.0.1:9/")
            .call()
            .unwrap_err();
        assert!(matches!(erreur, ureq::Error::RequireHttpsOnly(_)), "{erreur}");
    }
}

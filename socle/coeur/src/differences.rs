//! Les différences entre deux documents JSON, champ par champ : ce qu'un enregistrement des réglages a changé, ou ce
//! qu'une restauration remettrait. Les champs dont le nom évoque un secret sont masqués : les secrets n'ont rien à
//! faire dans ces fichiers (contrat), mais une erreur d'appli ne doit pas les afficher pour autant.

use serde::Serialize;
use serde_json::Value;

/// Un champ qui diffère. `None` : absent de ce côté.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Difference {
    /// Le chemin du champ, ses clés séparées par des points (`fond.vitesse`).
    pub champ: String,
    pub avant: Option<String>,
    pub apres: Option<String>,
}

/// Ce qui remplace la valeur d'un champ qui pourrait être secret.
pub const MASQUE: &str = "(masqué)";

/// Un nom de champ qui évoque un secret.
fn sensible(cle: &str) -> bool {
    let cle = cle.to_lowercase();
    [
        "secret",
        "jeton",
        "token",
        "motdepasse",
        "mot_de_passe",
        "password",
        "cle",
        "key",
    ]
    .iter()
    .any(|mot| cle.contains(mot))
}

/// Une valeur lisible : le texte sans guillemets, le reste en JSON compact, ses champs sensibles masqués.
fn lisible(valeur: &Value) -> String {
    match valeur {
        Value::String(texte) => texte.clone(),
        autre => masquer(autre).to_string(),
    }
}

/// Un objet absent de l'autre côté, ou une liste, se montre en entier : ce qu'il contient suit la même règle.
fn masquer(valeur: &Value) -> Value {
    match valeur {
        Value::Object(champs) => champs
            .iter()
            .map(|(cle, dedans)| {
                let montre = if sensible(cle) {
                    MASQUE.into()
                } else {
                    masquer(dedans)
                };
                (cle.clone(), montre)
            })
            .collect(),
        Value::Array(liste) => liste.iter().map(masquer).collect(),
        simple => simple.clone(),
    }
}

fn parcourir(
    chemin: &str,
    avant: Option<&Value>,
    apres: Option<&Value>,
    masquer: bool,
    sortie: &mut Vec<Difference>,
) {
    match (avant, apres) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let mut cles: Vec<&String> = a.keys().chain(b.keys()).collect();
            cles.sort();
            cles.dedup();
            for cle in cles {
                let sous = if chemin.is_empty() {
                    cle.clone()
                } else {
                    format!("{chemin}.{cle}")
                };
                parcourir(&sous, a.get(cle), b.get(cle), masquer || sensible(cle), sortie);
            }
        }
        (a, b) if a == b => {}
        (a, b) => {
            let montrer = |v: Option<&Value>| v.map(|v| if masquer { MASQUE.to_owned() } else { lisible(v) });
            sortie.push(Difference {
                champ: chemin.to_owned(),
                avant: montrer(a),
                apres: montrer(b),
            });
        }
    }
}

/// Les champs qui diffèrent de `avant` à `apres`, dans l'ordre de leurs chemins. Un objet est comparé clé par clé ;
/// une liste ou une valeur simple, en entier.
pub fn entre(avant: &Value, apres: &Value) -> Vec<Difference> {
    let mut sortie = Vec::new();
    parcourir("", Some(avant), Some(apres), false, &mut sortie);
    sortie
}

/// Comme [`entre`], mais sous `section` ne sortent que les noms du premier niveau qui diffèrent, leurs valeurs
/// masquées : ni les valeurs, ni les clés qu'elles contiennent.
pub fn entre_sans_les_valeurs_de(avant: &Value, apres: &Value, section: &str) -> Vec<Difference> {
    let vide = serde_json::Map::new();
    let objet = |v: &Value| {
        v.get(section)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_else(|| vide.clone())
    };
    let (a, b) = (objet(avant), objet(apres));
    let mut cles: Vec<&String> = a.keys().chain(b.keys()).collect();
    cles.sort();
    cles.dedup();
    let mut sortie: Vec<Difference> = cles
        .into_iter()
        .filter(|cle| a.get(*cle) != b.get(*cle))
        .map(|cle| Difference {
            champ: format!("{section}.{cle}"),
            avant: a.get(cle).map(|_| MASQUE.to_owned()),
            apres: b.get(cle).map(|_| MASQUE.to_owned()),
        })
        .collect();
    let dedans = format!("{section}.");
    sortie.extend(
        entre(avant, apres)
            .into_iter()
            .filter(|d| d.champ != section && !d.champ.starts_with(&dedans)),
    );
    sortie
}

/// Une ligne pour le journal : au plus `max` champs, puis leur nombre restant.
pub fn resumer(differences: &[Difference], max: usize) -> String {
    let montrer = |v: &Option<String>| v.clone().unwrap_or_else(|| "(absent)".to_owned());
    let mut morceaux: Vec<String> = differences
        .iter()
        .take(max)
        .map(|d| format!("{} : {} → {}", d.champ, montrer(&d.avant), montrer(&d.apres)))
        .collect();
    if differences.len() > max {
        morceaux.push(format!("et {} autre(s)", differences.len() - max));
    }
    morceaux.join(" ; ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seuls_les_champs_changes_sont_rendus() {
        let avant = json!({ "fond": { "vitesse": "normale", "actif": true }, "format": 1, "appli": {} });
        let apres =
            json!({ "fond": { "vitesse": "rapide", "actif": true }, "format": 1, "appli": { "seuil": 3 } });
        let d = entre(&avant, &apres);
        assert_eq!(
            d,
            [
                Difference {
                    champ: "appli.seuil".to_owned(),
                    avant: None,
                    apres: Some("3".to_owned())
                },
                Difference {
                    champ: "fond.vitesse".to_owned(),
                    avant: Some("normale".to_owned()),
                    apres: Some("rapide".to_owned())
                },
            ]
        );
        assert_eq!(resumer(&d, 1), "appli.seuil : (absent) → 3 ; et 1 autre(s)");
        assert!(entre(&avant, &avant).is_empty());
    }

    #[test]
    fn un_champ_qui_evoque_un_secret_est_masque() {
        let d = entre(
            &json!({ "appli": { "jetonGithub": "a" } }),
            &json!({ "appli": { "jetonGithub": "b" } }),
        );
        assert_eq!(d[0].avant.as_deref(), Some(MASQUE));
        assert_eq!(d[0].apres.as_deref(), Some(MASQUE));
        let d = entre(
            &json!({ "acces": { "nom": "x" } }),
            &json!({ "acces": { "nom": "y" } }),
        );
        assert_eq!(d[0].apres.as_deref(), Some("y"));
        // Tout ce qui est sous une clé sensible est masqué.
        let d = entre(
            &json!({ "secrets": { "a": 1 } }),
            &json!({ "secrets": { "a": 2 } }),
        );
        assert_eq!(d[0].apres.as_deref(), Some(MASQUE));
    }

    #[test]
    fn un_objet_ou_une_liste_montres_en_entier_gardent_leurs_champs_masques() {
        let apres = json!({
            "compte": { "nom": "a", "motDePasse": "x1" },
            "acces": [{ "jeton": "x2", "lieu": "b" }],
        });
        let texte = resumer(&entre(&json!({}), &apres), 8);
        assert!(!texte.contains("x1") && !texte.contains("x2"), "{texte}");
        assert!(
            texte.contains(r#""nom":"a""#) && texte.contains(r#""lieu":"b""#),
            "{texte}"
        );
    }

    #[test]
    fn des_types_differents_se_comparent_en_entier() {
        let d = entre(&json!({ "a": [1, 2] }), &json!({ "a": "x" }));
        assert_eq!(d[0].avant.as_deref(), Some("[1,2]"));
        assert_eq!(d[0].apres.as_deref(), Some("x"));
    }
}

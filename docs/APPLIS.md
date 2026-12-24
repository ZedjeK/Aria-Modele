# Les applis de la famille

Fichier du dépôt modèle seulement : `init.ps1` le retire de l'appli créée.

Une ligne par appli publique. Relevé le 2026-12-24 par `.\tools\etat-flotte.ps1`, qui donne aussi la PR de montée
ouverte, les workflows absents, les modules activés, les droits administrateur, les PR Dependabot ouvertes, le ruleset et
la dernière analyse CodeQL ; à relancer pour un état à jour. Toutes les applis migrent vers la stack `rust-tauri`
(décision 0001), une à la fois.

| Appli | Stack actuelle (GitHub) | Dernière version | Socle épinglé | Socle commun | Ordre de migration |
| --- | --- | --- | --- | --- | --- |
| Aria-Atrium (ex-Pilote) | Rust | v1.0.0 | v2.20.0 | à jour | faite |
| Aria-Cockpit | Rust | v0.32.0 | v2.20.0 | à jour | faite |
| Aria-Compagnon | aucune (dépôt vide) | aucune | aucun | sans objet | à décider par l'auteur |
| Aria-Etabli | PowerShell | aucune | v2.20.0 | à jour | faite le 9 décembre 2026 |
| Aria-JDR | Rust | v0.3.0 | v2.20.0 | à jour | faite |
| Aria-MD | TypeScript | v0.4.0 | v2.20.0 | à jour | faite |
| Aria-Plume | JavaScript | v0.41.0 | aucun | sans objet | à décider par l'auteur |
| Aria-Portail | PowerShell | aucune | v2.20.0 | à jour | faite |
| Aria-Scope | Go | v0.6.0 | aucun | sans objet | à décider par l'auteur |
| Aria-Shield | Rust | v0.12.0 | v2.20.0 | à jour | faite |
| Aria-Studio | Rust | v3.0.2 | v2.20.0 | à jour | faite |
| Aria-Vault | Rust | v0.9.3 | v2.20.0 | à jour | faite |

« Stack actuelle » est le langage principal que GitHub attribue au dépôt : Aria-Etabli, Aria-MD et Aria-Portail sont sur
`rust-tauri` même si GitHub les compte autrement. « Socle épinglé » est le tag d'`aria-coeur` lu dans les `Cargo.toml`
de l'appli ; « aucun » veut dire qu'elle n'est pas encore sur le socle, et le workflow « Essai des applis » la laisse de
côté. « Socle commun » compte les fichiers de `tools/socle.txt` absents de l'appli ou différents de ceux du modèle au
tag qu'elle épingle ; `.\tools\verifier-socle.ps1`, lancé dans l'appli, les nomme. « faite » sans date : la date de la
migration n'a pas été relevée.

Aria-Pilote a été renommée Aria-Atrium sur GitHub ; l'ancienne adresse y mène encore.

# Journal du dépôt modèle

Fichier du dépôt modèle seulement : `init.ps1` le retire de l'appli créée.

Une section par version du modèle, la plus récente en haut. Chaque section dit ce qui a changé et, surtout, **ce qu'il
faut reporter dans les applis déjà créées** : `.\tools\verifier-socle.ps1` signale les fichiers du socle en retard,
mais pas les fichiers à marqueurs (workflows, README, fiche, squelette) ni les gestes à faire à la main.

## v2.2.2

La recette sait mesurer le budget de la fiche : mémoire au repos et délai d'ouverture. Rien ne casse : une appli passe
de la v2.2.1 à la v2.2.2 par la PR « Monter le socle ».

### Ce qui change

| PR | Sujet |
| --- | --- |
| #109 | Recette : nouvelle section « Budget », deux cases à cocher sur la prerelease. Mémoire au repos : l'appli sur l'Accueil, sans tâche ni action pendant deux minutes, processus WebView2 compris, relevée dans le Gestionnaire des tâches. Délai d'ouverture : du double clic sur l'exe à la fenêtre utilisable, sur trois lancements, le plus lent retenu. La taille de l'exe vient toujours de `BUILDINFO.txt` |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.2.2. Ni l'un ni l'autre ne change
de contenu. Pas de changement de format de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` le signale ; à recopier tel quel) : modifié `docs/RECETTE.md` (nouvelle
section « Budget »).

**Recette** : la section « Budget » de `docs/RECETTE.md`. Les deux valeurs relevées se comparent à la ligne « Budget »
de la fiche de l'appli ; un budget dépassé se dit dans les notes de la version (`docs/CONTRAT.md`, Cap).

## v2.2.1

La fenêtre se déplace par toute la bande du haut, et sa mise en page tient de la plus petite taille (900 × 600) au
plein écran. Rien ne casse : une appli passe de la v2.2.0 à la v2.2.1 par la PR « Monter le socle ».

### Ce qui change

| PR | Sujet |
| --- | --- |
| #103 | Bande du haut : la barre de titre entière (chemin et pastilles compris) et le bloc du logo du menu latéral déplacent la fenêtre ; seuls réduire, agrandir et fermer restent à part. Fenêtre étroite : le chemin et chaque pastille tiennent sur une ligne (sous 1060 px, le détail d'une pastille passe dans son infobulle), le texte d'une case reste à côté d'elle, les boutons des raccourcis restent alignés, la phrase du bandeau se replie au lieu d'être coupée. Banc de rendu `npm run rendu` dans `socle/interface` : cinq tailles, de 900 × 600 à 2560 × 1440, contrôlées à chaque PR du modèle |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.2.1. `aria-coeur` ne change pas
de contenu ; `aria-interface` porte les corrections. Pas de changement de format de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md`
(Fenêtre, nouvelle règle Taille), `docs/GUIDE.md` (nouvelle section « La fenêtre ») et `docs/RECETTE.md` (nouvelle
section « Fenêtre »).

**Code de l'appli** : une page de l'appli qui pose ses propres cases ou rangées de boutons suit la règle Taille du
contrat ; la vérifier à 900 × 600.

**Recette** : la section « Fenêtre » de `docs/RECETTE.md`.

## v2.2.0

Les cinq modules en option du contrat, par l'API de Windows et sans greffon Tauri (décision 0011), et l'annulation
des tâches longues rendue testable. Rien ne casse : une appli passe de la v2.1.0 à la v2.2.0 par la PR « Monter le
socle », et n'active un module que si elle le veut.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #95 | Module « Fichiers et dossiers » (`fichiers`) : fenêtres « Ouvrir », « Enregistrer » et « Choisir un dossier » de Windows, glisser-déposer (`ZoneDepot`), fichiers ouverts depuis l'Explorateur, chemins accordés, copie avant réécriture (`fichiers::reecrire`), associations de types de fichiers dans `HKCU`, retirées à la désinstallation ; décision 0011 |
| #96 | Module « Notifications » (`notifications`) : notifications de Windows, réglage `notifications`, aucune quand la fenêtre est devant, un clic ramène la fenêtre, inscription retirée à la désinstallation |
| #97 | Module « Raccourcis clavier globaux » (`raccourcis`) : déclarés par l'appli, modifiables et coupables dans les Paramètres (réglage `raccourcis`), conflits signalés, jamais forcés |
| #98 | Module « Droits administrateur » (`droits`) : une opération déclarée, lancée seule par une copie élevée de l'exe après l'accord de Windows ; empreinte de l'exe et absence de `.dll` vérifiées |
| #99 | Module « Échanges entre applis » (`echanges`) : service sur `127.0.0.1`, port fixe ou libre annoncé dans `.Aria\echanges\`, jeton, `POST` seulement, accord de l'utilisateur pour une action ; `echanges::appeler` |
| #100 | Tâches longues : annulation testée dans le socle ; essai de 10 s dans le squelette (exemple à retirer d'une appli réelle) |
| #101 | Décisions 0012 (sauvegarde hors du PC par un export chiffré) et 0013 (fin de vie par une version d'adieu) |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.2.0. `reglages.json` gagne
`notifications` et `raccourcis`, lus avec leur valeur par défaut : pas de changement de format. Un module s'active par
sa fonction dans `appli/Cargo.toml` (`features = ["fenetre", "fichiers", …]`) ; son mode d'emploi est dans
`socle/LISEZ-MOI.md`, et la fiche de l'appli le déclare.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveaux
`docs/decisions/0011-modules-par-windows.md`, `0012-sauvegarde-hors-du-pc.md`, `0013-fin-de-vie-d-une-appli.md` ;
modifiés `docs/CONTRAT.md` (modules en option), `docs/GUIDE.md` (fichiers, notifications, raccourcis, droits,
échanges), `docs/RECETTE.md` (modules en option, tâche longue), `docs/decisions/LISEZ-MOI.md`, `tools/socle.txt`.

**Fichiers à marqueurs, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `docs/FICHE.md` | « Droits administrateur » nomme les opérations élevées ; « Écritures hors du dossier de données » cite les associations, l'inscription aux notifications et l'annonce des échanges |

**Recette** : la section « Modules en option » de `docs/RECETTE.md`, pour chaque module activé.

## v2.1.0

Deux retours de la recette de la v2.0.0 et une protection de la chaîne d'outils. Rien ne casse : une appli passe de
la v2.0.0 à la v2.1.0 par la PR « Monter le socle ».

### Ce qui change

| PR | Sujet |
| --- | --- |
| #91 | Dependabot ne monte plus `aria-coeur` ni `aria-interface` seul (le workflow « Monter le socle » les monte ensemble) ; `build.ps1` et `tools\tester.ps1` refusent un Rust installé pour l'hôte GNU et disent comment passer à MSVC (décision 0010) |
| #92 | Réglages : le journal dit quels champs ont changé (`fond.vitesse : normale → rapide`, secrets masqués) ; avant de restaurer une sauvegarde, le Journal montre ce qui changerait (commande `comparer_sauvegarde`) |
| #93 | Désinstallation : case « Supprimer aussi mes données », décochée d'office ; cochée, tout le dossier de données est effacé une fois l'appli fermée, jamais le dossier commun `.Aria` |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.1.0 ; rien d'autre à faire dans
le code de l'appli.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md`
(Désinstallation), `docs/GUIDE.md` (Désinstaller) et `docs/RECETTE.md` (réglages changés, restauration, effacement des
données).

**Fichiers du squelette, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `.github/dependabot.yml` | `ignore: - dependency-name: "aria-coeur"` dans le bloc `cargo`, `ignore: - dependency-name: "aria-interface"` dans le bloc `npm` |
| `build.ps1`, `tools/tester.ps1` | contrôle de l'hôte Rust (MSVC) au début, sous Windows |

**Recette** : les trois nouvelles lignes de `docs/RECETTE.md` (« Restauration et désinstallation »).

## v2.0.0

Socle partagé au lieu de copié, installation pour toutes les applis, modèles et moteurs partagés : décisions 0007
à 0010. La v1 est gelée : plus aucune appli n'est créée avec elle.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #76 | Décisions d'architecture : 0007 à 0010, la v2 du modèle |
| #77 | Contrat v2 et recette commune (`docs/RECETTE.md`) |
| #78 | Socle Rust partagé : crate `aria-coeur` dans `socle/coeur`, fenêtre Tauri comprise ; le squelette ne garde que son identité et ses commandes |
| #79 | Interface partagée : paquet `aria-interface` dans `socle/interface` (thème, composants, fenêtre, dialogues, Journal, Paramètres, installation, menu de l'icône) |
| #81 | Publication du socle : release du dépôt modèle avec l'archive `aria-interface-X.Y.Z.tgz` (`socle-release.yml`), PR hebdomadaire « Monter le socle » dans chaque appli (`monter-socle.yml`), CodeQL du modèle sur le Rust et le TypeScript du socle |
| #83 | Corrections de l'audit : raccourci du Bureau jamais remplacé s'il pointe ailleurs (I1), réglages au format versionné, lus champ par champ et sauvegardés avant réécriture (I2), tailles plafonnées des mises à jour (M4), copies et mesures hors du fil de la fenêtre (M5), noms réservés de Windows refusés pour les secrets (M6), notes, init.ps1 et modèle de PR (M3, M8 à M12) |
| #84 | Installation pour toutes (décision 0008) : plus de lancement sans installation ni de `--portable`, « Annuler » ferme l'appli, l'aperçu du zip demande de décompresser d'abord ; `init.ps1` perd l'option `-Installation` et les squelettes la clé `nonFournis` |
| #85 | Parcours communs du socle : assistant de premier lancement, bouton « Restaurer » des sauvegardes, tâches longues (progression, annulation, pastille), reprise des données d'une ancienne version, focus visible sur les boutons et les onglets, contraste de la palette vérifié |
| #86 | Modules du dossier commun (décision 0009) : `telechargement` (téléchargement vérifié), `moteur` (moteurs partagés, plage de versions, essai après mise à jour, registre d'usage), `carte-graphique` ; `socle/LISEZ-MOI.md` |
| #87 | Guide commun des applis (`docs/GUIDE.md`, au socle) et fiche projet v2 (socle, modules, moteurs et modèles, données reprises) |

### À reporter dans les applis

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) :

- nouveaux : `docs/decisions/0007-socle-partage.md`, `0008-installation-pour-toutes.md`,
  `0009-modeles-et-moteurs-partages.md`, `0010-windows-x64-seul.md` ;
- nouveaux : `docs/RECETTE.md`, `docs/GUIDE.md` ;
- modifiés : `docs/CONTRAT.md` (v2), `docs/decisions/0002-exe-portable.md`, `docs/decisions/LISEZ-MOI.md`,
  `tools/socle.txt`, `.github/pull_request_template.md`.

## v1.1.0 (proposée, pas encore taguée)

### Ce qui change

| PR | Sujet |
| --- | --- |
| #58 | Contrat public : `docs/CONTRAT.md`, au socle |
| #59 | Une promesse longue ne casse plus rustfmt dans l'appli créée |
| #60 | Désinstallation : bouton « Désinstaller » dans les Paramètres |
| #61 | Sans dépendance : WebView2 détecté, runtime Visual C++ vérifié |
| #62 | CI : analyse des scripts PowerShell par PSScriptAnalyzer |
| #63 | Dépendances Rust : cargo deny, liste des licences par cargo-about |
| #64 | Dépendances : cookie 0.18.3 (faille) |
| #65 | Dépendances : time remplace chrono dans le cœur |
| #66 | CI : Node.js épinglé par `.node-version` |
| #68 | Release : signature Authenticode par SignPath, préparée et coupée |
| #69 | Diagnostic : bouton « Exporter le diagnostic » |
| #70 | Fiche : cap de la prochaine version et budgets ; taille de l'exe dans `BUILDINFO.txt` |
| #71 | Décisions d'architecture : `docs/decisions/` |
| #72 | `CONTRIBUTING.md` |
| #73 | Ce journal |
| #74 | État de la flotte : `tools/etat-flotte.ps1` et `docs/APPLIS.md`, réservés au modèle |

Pas encore faits, faute des clés minisign : signature des mises à jour, canal d'essai, recette et chaîne de release
complète.

### À reporter dans les applis

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) :

- nouveaux : `docs/CONTRAT.md`, `CONTRIBUTING.md`, `PSScriptAnalyzerSettings.psd1`, `docs/decisions/` (sept fichiers) ;
- modifiés : `tools/socle.txt`, `tools/verifier-release.ps1` (empreinte de `Cargo.lock` dans `LICENCES-TIERS.txt`),
  `docs/releases/LISEZ-MOI.md`.

**Fichiers à marqueurs, à reporter à la main** (en remplaçant `{{NOM}}` par le nom de l'appli) :

| Fichier | Ce qui change |
| --- | --- |
| `.github/workflows/tests.yml` | étape « Analyse des scripts PowerShell » |
| `.github/workflows/tests.yml`, `release.yml` (bloc des outils) | `setup-node` par `node-version-file: .node-version` ; `taiki-e/install-action` (cargo-deny 0.20.2, cargo-about 0.9.3) |
| `.github/workflows/release.yml` | trois étapes de signature SignPath (coupées), `timeout-minutes: 60`, `actions: read`, gestes d'activation en tête |
| `.github/ISSUE_TEMPLATE/bug.yml` | champ « Diagnostic » à la place de « Extrait du journal » |
| `tools/empaqueter.ps1` | taille de l'exe dans `BUILDINFO.txt` |
| `README.md` | Windows 11 ou 10 22H2, « Si ça ne marche pas », « Désinstaller », signalement par le diagnostic, cargo-deny, `.node-version`, lien vers la politique de signature |
| `docs/FICHE.md` | quatre lignes : objectif de la prochaine version, non-objectifs, plateformes, budget |
| `docs/POLITIQUE-SIGNATURE.md` | nouveau |
| `LICENCES-TIERS.txt` | les blocs « Tauri » et « Autres crates » deviennent la partie générée (lignes repères) |

**Squelette rust-tauri** (à reporter fichier par fichier, ou par une migration de l'appli) : `.node-version`,
`deny.toml`, `about.toml`, `about.hbs`, `tools/licences-rust.ps1`, `tools/tester.ps1` (runtime Visual C++,
cargo deny), `coeur` (désinstallation, diagnostic, `time` au lieu de `chrono`, `#[rustfmt::skip]` sur `PROMESSE`),
`appli` (désinstallation, WebView2, diagnostic), interface (Paramètres, Journal, dialogue de désinstallation),
`Cargo.lock` (cookie 0.18.3, time).

**Gestes à la main** :

- compléter les quatre nouvelles lignes de `docs/FICHE.md` : `verifier-release.ps1` les exige avant une version ;
- avant la prochaine version : `.\tools\licences-rust.ps1` (cargo-about 0.9.3) ;
- rien pour la signature SignPath tant que l'appli n'est pas acceptée par la fondation ; avant de l'activer :
  ZedjeK/Aria-Modele#67 (signature dans un job séparé).

## v1.0.0

Première version publiée du modèle : stack `rust-tauri` seule, contrat des applis tenu par le squelette (dossier de
données, journal, secrets DPAPI, icône de notification, démarrage automatique, installation par l'exe, mises à jour
vérifiées), interface sur le modèle d'Aria Studio et d'Aria Cockpit.

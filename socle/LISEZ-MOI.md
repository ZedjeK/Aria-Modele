# Socle partagé des applis Aria

Ce que toute appli Aria reçoit du dépôt modèle au lieu de le recopier (décision 0007). Le contrat qu'il tient est
[docs/CONTRAT.md](../docs/CONTRAT.md).

| Dossier | Contenu | Comment l'appli le reçoit |
| --- | --- | --- |
| `coeur/` | crate Rust `aria-coeur` | dépendance git du dépôt modèle, épinglée sur le tag `vX.Y.Z`, dans `appli/Cargo.toml` |
| `interface/` | paquet npm `aria-interface` | archive `aria-interface-X.Y.Z.tgz` jointe à la release `vX.Y.Z`, dans `interface/package.json` |

La crate et le paquet ont la version du dépôt modèle ; `tools\tester-squelettes.ps1` vérifie qu'elles sont égales.
Un tag `vX.Y.Z` lance `socle-release.yml`, qui emballe le paquet et crée la release en brouillon ; une fois la release
publiée, le workflow « Monter le socle » de chaque appli ouvre la PR qui la monte.

## Crate `aria-coeur`

Toujours là : identité, dossier de données, réglages (format versionné, lecture champ par champ), journal,
sauvegardes et restauration, secrets (DPAPI), diagnostic, démarrage avec Windows, installation, désinstallation,
mises à jour, reprise des données d'une ancienne version, dossier commun (`%USERPROFILE%\.Aria`), programmes attachés
à la vie de l'appli (`enfants::attacher`), plantage noté (une panique va au journal, puis une boîte de Windows la dit
avant l'arrêt de l'exe ; posé par `fenetre::lancer`).

Fonctions (`features`) à activer dans `appli/Cargo.toml` :

| Fonction | Ce qu'elle apporte | État |
| --- | --- | --- |
| `fenetre` | la fenêtre Tauri, le lancement, les commandes du socle, l'icône, les tâches longues ; toute appli l'active | disponible |
| `http` | le client HTTPS partagé (`aria_coeur::http`) : TLS, certificats et proxy de Windows ; activé par `fenetre` et `telechargement` | disponible |
| `telechargement` | téléchargement vérifié : HTTPS, taille et SHA-256 contrôlés, reprise d'un téléchargement coupé (sans réseau si tout était arrivé) ; d'une source à compte avec `telecharger_avec_jeton` (voir « Téléchargement d'une source à compte ») | disponible |
| `moteur` | moteurs locaux partagés : versions côte à côte, plage acceptée, essai après mise à jour, registre d'usage, effacement sur demande | disponible |
| `carte-graphique` | mémoire vidéo occupée, déclarée dans le dossier commun | disponible |
| `fichiers` | fenêtres « Ouvrir », « Enregistrer » et « Choisir un dossier » de Windows, glisser-déposer (`ZoneDepot`), fichiers ouverts depuis l'Explorateur, copie avant réécriture (`fichiers::reecrire`), associations de types de fichiers réglées dans les Paramètres | disponible |
| `liens` | ouvrir dans le navigateur une page HTTPS d'un hôte déclaré par l'appli (`Appli::liens`) : conditions d'un service, page des jetons, licence | disponible |
| `notifications` | notifications de Windows, réglage `notifications` dans les Paramètres, aucune quand la fenêtre est devant, un clic ramène la fenêtre | disponible |
| `raccourcis` | raccourcis clavier globaux déclarés par l'appli, modifiables et désactivables dans les Paramètres, conflits signalés | disponible |
| `droits` | une opération déclarée, lancée seule avec les droits administrateur après l'accord de Windows | disponible |
| `corbeille` | des fichiers et des dossiers envoyés à la corbeille de Windows, un bilan par élément ; ce qu'elle effacerait pour de bon est refusé | disponible |
| `reglages-windows` | réglages de Windows changés par l'appli puis rendus : valeur d'origine gardée avant le changement, relue avant d'être oubliée | disponible |
| `echanges` | service sur la boucle locale pour les autres applis Aria, appel du service d'une autre appli, accord de l'utilisateur pour une action | disponible |

**Secrets et identité** : la clé de DPAPI dépend du nom de l'appli. `secrets::Dpapi` refuse donc de chiffrer tant
que l'appli n'a pas défini son identité (`identite::est_definie()`) : sinon le secret serait chiffré sous l'identité
« Essai » des tests et ne se relirait plus une fois l'appli lancée. `fenetre::lancer` la définit ; un outil en ligne
de commande de l'appli (diagnostic, essai) appelle `identite::definir` avant de toucher aux secrets, et ses tests
aussi s'ils chiffrent avec la vraie DPAPI. Entre tests, l'ordre ne compte pas : chacun peut définir la même identité,
même si un autre a déjà lu « Essai » (`http::configuration()` la met dans le `User-Agent`).

**Le socle avant `fenetre::lancer`** : tant que l'identité n'est pas définie, il répond pour « Essai ».
`Dossier::du_profil()` rend `.Aria-Essai`, et `installation::lancement` ne reconnaît pas l'exe de l'appli : il répond
`Developpement`. Une appli qui s'en sert dans `main` définit donc son identité en première ligne, et lance avec la
même :

```rust
fn main() {
    // Un refus revient dans `fenetre::lancer`, qui le montre.
    let _ = identite::definir(IDENTITE);
    // … le socle répond maintenant pour l'appli …
    fenetre::lancer(IDENTITE, appli());
}
```

Si le socle a servi avant, `fenetre::lancer` refuse de démarrer et le dit : l'appli a pu garder un chemin de « Essai ».
Un exe qui ne passe pas par `fenetre::lancer` peut faire ce contrôle lui-même (`identite::verifier_definie_d_abord`).

**Moteur d'une appli lancée en administrateur** : `moteurs::a_lancer` refuse le dossier commun à une appli élevée.
Donne-lui `fenetre::installation::est_eleve()`, sans fonction en option, jamais `false` en dur.

**Dossier commun et verrous** : `Commun::verrouiller` est un verrou court, le temps de relire un fichier, de le
changer et de l'écrire. Ne le tiens jamais pendant un téléchargement ni un essai : aucune autre appli n'écrirait
pendant ce temps. Il attend 3 secondes au plus qu'une autre appli le rende, et part avec son processus, même tué. Un
moteur a son propre verrou, que `moteurs::mettre_a_jour` et `moteurs::effacer` prennent seuls : les autres applis
écrivent pendant qu'il s'installe. Une version dont l'essai n'a pas abouti n'est ni choisie ni « déjà là » :
l'installation suivante la retire et recommence.

**Modèles partagés** : `moteurs::declarer_modele` dit que l'appli se sert d'un modèle de `modeles\`, et
`moteurs::oublier_modele` (socle 2.20.0) qu'elle ne s'en sert plus, quand elle le supprime ou en change ; sinon les
autres applis la nommeraient toujours. Avant de supprimer un modèle, montre `moteurs::utilisateurs_du_modele` : une
erreur veut dire qu'on ne sait pas qui s'en sert, pas que personne ne s'en sert.

Le démarrage avec Windows, l'icône de notification et la recherche quotidienne d'une mise à jour (décision 0025) ne sont
pas des fonctions : ils viennent de `en_fond` dans l'identité de l'appli.
L'entrée de `Run` porte le nom de l'exe, et Windows ne distingue pas les majuscules : l'ancienne version d'une
refonte a pu laisser la sienne sous le même nom (`aria-vault` pour `Aria-Vault`), vers son propre exe. La case n'est
cochée que si l'entrée lance l'exe en cours (`demarrage::lance`), et l'exe installé la reprend à son lancement
(`demarrage::windows::suivre`) : le choix de l'utilisateur est gardé, une désactivation faite dans Windows aussi.

Les modules passent par l'API de Windows, sans greffon Tauri (décision 0011) : une appli n'ajoute que la fonction
dans `appli/Cargo.toml`. Les commandes et la capacité d'un module ne sont publiées que si sa fonction est activée
(`MODULES` dans `src/fenetre/liste.rs`).

### Client HTTPS

Toujours là, avec la fonction `fenetre`. Toute requête de l'appli vers Internet part du client du socle :

```rust
use std::time::Duration;
use aria_coeur::http;

let reponse = http::client(Duration::from_secs(30)).get("https://api.exemple.fr/etat").call();
// Réglages en plus (en-têtes, délai de connexion seul…) : partir de la configuration du socle.
let agent: http::ureq::Agent = http::configuration().timeout_connect(Some(Duration::from_secs(10))).build().into();
```

- HTTPS seulement, TLS de Windows (SChannel) avec ses certificats, proxy de Windows, `User-Agent` « Aria-Nom/version ».
- Un service de la boucle locale en HTTP (un moteur local sur `127.0.0.1`) : `http::configuration_locale()` (socle
  2.20.0), pour lui seul. HTTPS y est levé, et la demande va droit au service : ni proxy, qui ne sert qu'à sortir du PC,
  ni redirection suivie. Le reste de la configuration est gardé.
- `http::ureq` donne les types de `ureq` (erreurs, réponses) à la version du socle : l'appli n'ajoute pas sa propre
  dépendance à `ureq`.
- **Pourquoi c'est obligatoire** : `ureq` est compilé avec le TLS de Windows seul, mais son TLS par défaut est
  `rustls`. Un client construit sans le choisir panique à sa première requête HTTPS, et l'appli se ferme. La règle
  `disallowed-methods` de `clippy.toml` refuse de construire un client `ureq` ailleurs que dans le socle.
- Les tests de l'appli passent souvent par un faux client : ils ne jouent pas le TLS. Chaque connexion sortante est
  essayée en vrai avant la release (recette).

### Téléchargement d'une source à compte

Un fichier réservé aux comptes (un modèle de Hugging Face qui demande d'accepter ses conditions) se télécharge avec le
jeton de l'utilisateur, gardé dans `secrets\` :

```rust
use aria_coeur::telechargement::{self, Attendu, Jeton};

let Some(valeur) = coffre.lire("huggingface")? else {
    return Err("jeton Hugging Face à saisir dans les Paramètres".into());
};
let jeton = Jeton { hote: "huggingface.co".into(), valeur };
telechargement::telecharger_avec_jeton(&attendu, &jeton, &cible, avancer, annulee)?;
```

L'adresse doit être sur l'hôte du jeton, en HTTPS. Le jeton part en `Authorization: Bearer …` vers cet hôte seulement :
la redirection vers le stockage où le fichier vit vraiment (une adresse signée et temporaire) se suit sans lui, et
`ureq` le retire de lui-même (`RedirectAuthHeaders::SameHost`). Taille, empreinte et reprise restent celles de
`telecharger`. La valeur du jeton n'apparaît ni dans un message d'erreur ni dans `{:?}`. Plus besoin de suivre les
redirections à la main dans l'appli.

### Fichiers et dossiers

```toml
aria-coeur = { …, features = ["fenetre", "fichiers"] }
```

- **Types de fichiers** : `Appli::new(…).types_de_fichiers(&[TypeFichier { extension: "md", description: "Document
  Markdown" }])`. Les Paramètres proposent de les associer, case par case ; rien n'est associé sans la case cochée.
- **Fenêtres de Windows** : `choisirFichiers`, `choisirDossier`, `choisirEnregistrement` dans l'interface.
- **Dépôt** : le composant `ZoneDepot`.
- **Ouverture depuis l'Explorateur** : `fichiersOuverts()` donne les fichiers reçus avant que la page soit prête, même
  plusieurs ouverts ensemble ; les suivants arrivent par l'événement `fichiers-ouverts`, à partir de cette première
  lecture seulement. Écoute d'abord, lis ensuite : aucun n'est perdu, ni donné deux fois.

  ```ts
  await ecouterFichiers('fichiers-ouverts', ouvrir);
  ouvrir(await fichiersOuverts());
  ```

- **Chemins accordés** : une commande de l'appli qui touche un fichier de l'utilisateur vérifie
  `fenetre::fichiers::accorde(&app, &chemin)` et réécrit par `fichiers::reecrire`, qui copie d'abord l'ancien
  contenu dans `sauvegardes\`. Le chemin est vérifié tel qu'il est écrit (pas de `..`), puis sur le disque, jonctions
  et liens suivis : il doit rester sous le chemin accordé. L'appli n'a pas à refaire ce contrôle.
- **Ce qu'un fichier réécrit garde** : ses droits, ses flux attachés, sa date de création, ses attributs ; un lien reste
  un lien. Là où Windows ne sait pas le faire (FAT, certains partages), ses droits seulement. S'ils ne peuvent pas être
  gardés, rien n'est écrit et l'erreur le dit. Une copie restaurée depuis le Journal suit la même règle. Windows fait
  l'échange en deux temps : si le courant se coupe entre les deux, le document peut manquer, et sa copie se restaure depuis
  le Journal. `donnees::ecrire_entier` ne garde rien de tel et se fait d'un seul geste : il est pour les fichiers de
  l'appli, et `reecrire` s'en sert dans le dossier de données.
- **Au journal** : une réécriture ou une restauration y note l'opération et la date de la copie, jamais le nom ni le
  dossier du fichier (décision 0022). L'appli tient la même règle dans les lignes qu'elle écrit elle-même.
- **Éditeur** : `fichiers::reecrire_en_gardant(dossier, &chemin, octets, garder)` ne garde que les `garder` copies les
  plus récentes de ce fichier ; la fiche de l'appli dit combien. Avec `reecrire`, aucune copie n'est jamais retirée.
- **Fichiers récents** : une appli à documents déclare `Appli::fichiers_recents()`. Après avoir ouvert un fichier,
  elle le note (`noterRecent(chemin)` dans l'interface, `fenetre::fichiers::noter_fichier_recent` en Rust) ; seul un
  chemin accordé entre dans la liste, `recents.json` du dossier de données. Le dialogue `FichiersRecents` du paquet
  les liste (un fichier disparu reste grisé) et rend accessible celui qu'on choisit avant d'appeler `ouvrir(chemin)`
  de l'appli. Les Paramètres montrent alors un panneau « Fichiers récents » : 10, 20 ou 50 gardés (20 par défaut,
  réglage `fichiersRecents`), et « Vider la liste ».
- **Dossiers récents** : `Appli::dossiers_recents(8)` tient une deuxième liste, à part, dans le même `recents.json` ;
  le nombre gardé est celui de l'appli. Mêmes appels, avec la liste en second argument :
  `noterRecent(chemin, 'dossiers')` (ou `fenetre::fichiers::noter_dossier_recent` en Rust), `lireRecents('dossiers')`,
  `<FichiersRecents liste="dossiers" … />`. Rouvrir un dossier rend accessible tout ce qu'il contient, comme le choisir
  dans la fenêtre de Windows. Une appli qui a déjà ses propres listes dans un fichier `recents.json` d'une autre forme le
  convertit avant de les confier au socle, qui lirait des listes vides.

### Liens

Une appli qui renvoie vers une page web (les conditions d'un service, la page où créer un jeton, une licence) déclare
ses hôtes, ceux de « Connexions sortantes » dans sa fiche :

```rust
Appli::new(contexte, commandes).liens(&["huggingface.co"]);
```

L'interface ouvre la page par `ouvrirLien(adresse)` ; le code Rust par `fenetre::liens::ouvrir(&app, adresse)`. Seule
une adresse en HTTPS vers l'un de ces hôtes exactement (un sous-domaine se déclare à part) s'ouvre, dans le navigateur
de l'utilisateur ; ni identifiant, ni port, ni virgule ou caractère hors d'une adresse web. Le journal note l'hôte,
pas l'adresse. Plus besoin d'un appel à `ShellExecuteW` dans l'appli.

### Notifications

```toml
aria-coeur = { …, features = ["fenetre", "notifications"] }
```

- Depuis Rust : `fenetre::notifications::notifier(&app, "Analyse finie", "12 fichiers analysés.")` ; depuis
  l'interface : `notifier(titre, texte)`. Les deux rendent `false` sans rien montrer si le réglage est décoché ou si
  la fenêtre est devant : la ligne d'état suffit alors.
- Titre coupé à 80 caractères, texte à 300, sans son. Une notification dit un événement que l'utilisateur doit voir
  (une tâche longue finie, une erreur qui l'attend), jamais une invitation à revenir dans l'appli.

### Raccourcis clavier globaux

```toml
aria-coeur = { …, features = ["fenetre", "raccourcis"] }
```

- **Déclaration** : `Appli::new(…).raccourcis(&[RaccourciDeclare { id: "capturer", description: "Capturer l'écran",
  par_defaut: Some("Ctrl+Alt+K") }])`. `par_defaut: None` : coupé tant que l'utilisateur n'en choisit pas un.
- **Réaction** : `Appli::sur_raccourci(|app, id| …)` côté Rust, ou `ecouter('raccourci', (id) => …)` dans
  l'interface ; les deux marchent fenêtre cachée.
- **Écriture** : `Ctrl+Alt+Maj+Win+Touche` (lettres, chiffres, F1 à F24, Espace, flèches, Début, Fin, PagePréc,
  PageSuiv, Inser, Suppr), avec Ctrl, Alt ou Win. `combinaisonDe(évènement)` l'écrit depuis une touche appuyée.

### Droits administrateur

```toml
aria-coeur = { …, features = ["fenetre", "droits"] }
```

- **Déclaration** : `Appli::new(…).operations_elevees(&[("regler-pare-feu", regler_pare_feu)])`, où
  `regler_pare_feu(&serde_json::Value) -> Result<serde_json::Value, String>`. Nom : minuscules, chiffres, tirets.
- **Lancement** : `fenetre::droits::executer_eleve(&app, "regler-pare-feu", &demande)`, depuis une commande `async`
  de l'appli : Windows demande l'accord, une copie élevée de l'exe fait l'opération et rien d'autre, sans fenêtre.
- **Dans l'opération** : rien ne se charge du dossier de données ni du dossier commun ; la demande est une entrée non
  fiable, à valider champ par champ.
- **Limite** : l'exe élevé est celui du dossier de l'utilisateur. Son empreinte prise au lancement est vérifiée, et
  aucun `.dll` ne doit être à côté, mais un programme lancé sous le même compte reste le risque, comme pour DPAPI
  (décision 0011) ; le README le dit dans « Limites à connaître ».

Une appli qui tourne élevée en permanence (décision 0017) ne se lance que depuis un dossier réservé aux
administrateurs. `reserve::windows::pourquoi_non_reserve(dossier)` dit pourquoi un dossier ne l'est pas, ou rien. Il
juge le chemin demandé (le dossier, puis chaque fichier lancé ou chargé) et tous ses parents : pouvoir renommer un parent suffit à remplacer l'exe. Il refuse un partage
réseau, un lien, un lecteur virtuel et un dossier sans droits ; une erreur de lecture vaut refus. Il ne pose aucun droit.

L'appli le déclare par `Appli::new(…).elevee_en_permanence()` (fonction `droits`). Le socle range alors le programme,
les mises à jour et la version gardée dans `%ProgramFiles%\Aria-<Nom>`, et contrôle ce dossier à l'installation, à la
mise à jour et au lancement. **L'interface tourne sans droits** (décision 0018), avec son dossier WebView2 dans le
profil. Ce qui exige les droits se déclare par `.operations_permanentes(LISTE, a_l_arret)` et se demande par
`fenetre::droits::demander_eleve(&app, "nom", json)`, depuis une commande `async` : le socle lance au besoin le
processus élevé (accord de Windows), qui ne sert que cette interface et s'arrête avec elle. Chaque opération reçoit le
SID du client (un réglage de l'utilisateur s'écrit sous `HKEY_USERS\<sid>`), valide ses valeurs et reste sans danger
quel que soit le demandeur. Il n'y a ni avancement ni annulation dans le canal : une opération longue lance un fil et
répond aussitôt, et la page suit avec `interroger_eleve(&app, "nom", json)`, qui ne note rien au journal quand elle
réussit et ne lance jamais le processus (décision 0019). Une lecture ne change rien.

Installer, mettre à jour, désinstaller et poser la tâche de démarrage passent par une copie élevée de l'exe, avec
l'accord de Windows. Les bibliothèques chargées viennent de `System32`, jamais du dossier de l'exe, et les variables
`WEBVIEW2_*` sont ignorées. « Démarrer avec Windows » inscrit l'interface comme pour toute appli, et, s'il y a des
opérations, une tâche planifiée qui lance le processus élevé. La première ligne de `main` est
`fenetre::proteger_lancement();` : sans elle, l'appli refuse de démarrer. Dans `appli/build.rs`,
`ELEVEE_EN_PERMANENCE` passe à `true`. L'exe ne demande pas les droits par son manifeste. Ouverte « en tant
qu'administrateur », une telle appli n'efface pas les données à la désinstallation : la case est fermée, et le dialogue
dit de la rouvrir d'un double-clic (socle 2.20.0).

**Livrer une bibliothèque** (celle d'un pilote, par exemple ; décision 0020), pour une appli élevée en permanence
seulement :

1. `build.ps1` la pose à plat dans `.work\sortie\`, depuis une source épinglée et vérifiée ; elle entre ainsi dans
   `fichiers.txt`.
2. L'appli la déclare : `Appli::new(…).elevee_en_permanence().dll_livrees(&[DllLivree { nom: "pilote.dll", sha256: "…" }])`
   (`aria_coeur::droits::DllLivree`). Vérifie dans les tests que l'empreinte est celle du fichier livré : une version
   dont elle diffère ne peut plus s'élever.
3. Elle la charge par `aria_coeur::droits::charger_dll_livree("pilote.dll")`, qui rend le module à passer à
   `GetProcAddress` ; jamais par son nom seul ni par un autre `LoadLibrary`.

La fiche projet la nomme (composants tiers, écritures hors du dossier de données) et dit ce que le pilote pose dans
Windows.

### Corbeille

```toml
aria-coeur = { …, features = ["fenetre", "corbeille"] }
```

Pour envoyer des fichiers et des dossiers à la corbeille de Windows, d'où l'utilisateur les remet en place :

```rust
#[tauri::command(async)]
pub fn jeter(etat: State<'_, Etat>, vus: State<'_, Vus>, chemins: Vec<PathBuf>) -> Result<Vec<Envoi>, String> {
    // L'interface n'est pas de confiance : ne part que ce que l'appli lui a montré.
    if !chemins.iter().all(|chemin| vus.contient(chemin)) {
        return Err("cet élément n'est pas dans la liste".to_owned());
    }
    Ok(aria_coeur::corbeille::envoyer(&etat.dossier, &chemins))
}
```

- **Un bilan par élément**, dans le même ordre : `{ chemin, issue, raison }`, où `issue` vaut `en-corbeille`, `refuse`
  (avec sa `raison`, en français) ou `perdu`. Un refus n'arrête pas les suivants.
- **Rien n'est effacé pour de bon.** Windows le fait sans rien dire quand la corbeille est coupée, sur un dossier
  réseau, ou pour un élément plus gros qu'elle ; pleine, elle efface ses plus anciens éléments. Tout cela est refusé
  avant d'y toucher, comme ce qui ne se vérifie pas (clé USB, carte mémoire) et un fichier resté en ligne (OneDrive) ;
  une garde arrête encore Windows pendant l'envoi. Un fichier qui s'avère trop gros malgré tout fait poser à Windows sa
  propre question : « Non » le garde.
- **Depuis l'appli, jamais depuis son processus élevé** : ouvert avec le compte d'un administrateur, il remplirait la
  corbeille de ce compte, où l'utilisateur ne retrouverait rien.
- **`perdu`** ne doit pas arriver : l'élément n'est plus là, et Windows ne dit pas l'avoir gardé (« Oui » à sa question,
  par exemple). L'appli le montre.
- **Un dossier part en entier ou pas du tout** ; un lien part sans sa cible, une page web sans son dossier d'images.
- **À l'appli** : montrer ce qui va partir et attendre l'accord de l'utilisateur, dire ce qui est resté et pourquoi,
  dire que la place n'est rendue qu'une fois la corbeille vidée. Le journal, tenu par le module, ne note que des
  nombres.

### Réglages de Windows à rendre

```toml
aria-coeur = { …, features = ["fenetre", "reglages-windows"] }
```

Pour ce que l'appli change dans Windows et promet de remettre comme avant : le DNS d'une carte, le plan d'alimentation,
une stratégie. L'appli dit comment lire et poser le réglage, le socle garde sa valeur d'origine :

```rust
use aria_coeur::reglages_windows::{Origines, ReglageWindows};

struct Plan;

impl ReglageWindows for Plan {
    type Valeur = String;
    fn nom(&self) -> String { "plan-alimentation".to_owned() }
    fn lire(&self) -> Result<String, String> { plan_actif() }
    fn poser(&self, plan: &String) -> Result<(), String> { activer_plan(plan) }
}

let origines = Origines::dans(etat.dossier.racine());
origines.changer(&Plan, &performances)?;
// … puis, quand l'appli n'en a plus besoin :
origines.rendre(&Plan)?;
```

- **Avant le changement**, la valeur d'origine est écrite dans `windows-origine.json` ; si elle ne peut pas l'être,
  Windows n'est pas touché. Un réglage qui n'existait pas se garde aussi : `Valeur` est alors un `Option`.
- **Après chaque écriture**, Windows est relu : une écriture acceptée sans effet est un échec. Un changement raté remet
  la valeur d'origine ; une restauration ratée la garde, pour un nouvel essai.
- **Changé depuis par quelqu'un d'autre** : `rendre` n'y touche pas et répond `Rendu::ChangeDepuis`.
- **Rien n'est rendu tout seul.** L'appli appelle `rendre` quand elle n'en a plus besoin, au lancement pour ce qu'un
  arrêt brutal a laissé (`a_rendre()` en donne les noms), et à la désinstallation (`a_la_desinstallation`). Au lancement,
  c'est dans le `setup` d'un greffon donné à `Appli::preparer` : relancer l'exe d'une appli ouverte ne doit rien rendre.
- **`Valeur`** ne porte que ce que l'appli pose, et se relit d'une version à l'autre ; `poser` rend la main une fois le
  réglage en place.
- **Appli élevée** : `Origines::dans` reçoit un dossier réservé aux administrateurs. Dans le profil, n'importe quel
  programme choisirait la valeur qu'elle remet avec ses droits.

### Échanges entre applis

```toml
aria-coeur = { …, features = ["fenetre", "echanges"] }
```

- **Proposer** : `Appli::new(…).echanges(8500, &[Echange { nom: "ajouter-note", description: "Ajouter une note",
  genre: Genre::Action, faire: ajouter_note }])`. Le port est celui de l'appli dans `docs/PORTS.md` ; s'il est pris,
  un port libre, annoncé de la même façon. `Genre::Lecture` répond sans accord ; `Genre::Action` attend l'accord de
  l'utilisateur (dialogue du socle) ; cinq demandes au plus l'attendent en même temps, les suivantes sont refusées
  sans être montrées (socle 2.20.0). La demande reçue par `faire` est une entrée non fiable.
- **Appeler** : `echanges::appeler(commun.racine(), "Notes", "ajouter-note", &demande, "Atlas")`, depuis une
  commande `async` (une action attend l'accord de l'autre côté, une minute au plus).
- **Protocole** : `POST /v1/<échange>`, `Host: 127.0.0.1:<port>`, `Authorization: Bearer <jeton>`,
  `X-Aria-Appli: <Nom>`, corps JSON d'un mégaoctet au plus ; réponse `{"ok": …}` ou `{"erreur": "…"}`.

### Icône de notification : état et menu

Pour une appli en arrière-plan (`en_fond`), l'icône dit ce que fait l'appli : délavée quand rien n'est actif, pleine
dès que quelque chose l'est, avec une pastille. Le socle ne devine rien : c'est l'appli qui le lui dit, à chaque
changement de son métier. Sans cet appel, l'icône reste sur « Rien d'actif », même quand le service tourne.

```rust
use aria_coeur::fenetre::icone;

// Le service démarre : icône pleine, ligne cyan dans le bloc « État » du menu.
icone::changer(&app, |etat| etat.actif = Some("coffre en marche".to_owned()));
// Il s'arrête : l'icône redevient délavée.
icone::changer(&app, |etat| etat.actif = None);
```

`en_cours` (pastille cyan), `attention` (pastille orange) et `information` (pastille bleue) se règlent de la même
façon (`aria_coeur::presence::EtatIcone`).

Une appli faite de plusieurs morceaux donne à chacun sa ligne dans le bloc « État » du menu :

```rust
use aria_coeur::presence::{LigneEtat, Ton};

icone::changer(&app, |etat| {
    etat.actif = Some("moteur d'images en marche".to_owned());
    etat.propres = vec![
        LigneEtat { ton: Ton::Actif, texte: "Moteur d'images : en marche".to_owned() },
        LigneEtat { ton: Ton::Attention, texte: "Dialogue : à installer".to_owned() },
    ];
});
```

- **Place** : après `attention` et `en_cours`, à la place d'`actif`, qu'elles détaillent, et avant `information`.
- **Ton** : il ne colore que la ligne. L'icône, sa pastille et l'infobulle ne viennent que des quatre textes ; ce qui
  doit se voir sans ouvrir le menu se dit par `attention`.
- **Limites** : 6 lignes au plus, coupées à 60 caractères. Le menu ne dépasse pas 640 px de haut : un bloc « État » trop
  long défile, et « Quitter » reste à l'écran.

Une alerte que la fenêtre montre aussi se retire de l'icône quand l'utilisateur ouvre la fenêtre :

```rust
Appli::new(contexte, commandes).sur_ouverture(|app| icone::changer(app, |etat| etat.attention = None));
```

Le rappel est appelé à chaque ouverture de la fenêtre principale : au lancement (sauf `--silencieux`), puis quand l'icône,
un second lancement ou une notification la ramène, même si elle était déjà là, derrière une autre. Jamais pendant la
proposition d'installation. Il tourne hors du fil de l'interface : il peut prendre son temps, la fenêtre ne l'attend pas.

Une appli dont le service doit reprendre à l'ouverture de session (un coffre que joignent les téléphones) le déclare :
tant que « Démarrer avec Windows » est décoché, l'icône passe en orange avec « ne démarrera pas avec Windows », dans
l'infobulle et le bloc « État », après l'alerte propre à l'appli s'il y en a une. La case est relue à la création de
l'icône, quand elle change et à chaque ouverture du menu (une désactivation faite dans Windows se voit aussi).

```rust
Appli::new(contexte, commandes).demarrage_attendu();
```

Le menu de l'icône a une ossature fixe (« Ouvrir », « État », « Paramètres », « Démarrer avec Windows »,
« Quitter »). Il se parcourt aussi au clavier : flèches, Début, Fin, Entrée, et Échap pour le ranger. L'appli y ajoute ses
propres lignes :

```rust
use aria_coeur::fenetre::icone::EntreeMenu;

const MENU: &[EntreeMenu] = &[
    EntreeMenu::agir("ouvrir-le-coffre", "Ouvrir le coffre"), // bloc « Agir sans ouvrir »
    EntreeMenu::aller_a("sauvegardes", "Sauvegardes"),        // « Aller à » : une page de l'interface
];

Appli::new(contexte, commandes)
    .menu_icone(MENU)
    .sur_menu(|app, id| {
        if id == "ouvrir-le-coffre" {
            ouvrir_le_coffre(app);
        }
    });

// Une ligne pas encore possible est grisée, puis réactivée quand elle le devient.
icone::activer_entree(&app, "ouvrir-le-coffre", false);
```

Une ligne « Agir » appelle le rappel hors du fil de l'interface, sans ouvrir la fenêtre ; une ligne « Aller à » ouvre
la fenêtre sur la page qui porte son identifiant (`aller-a`, comme `outils.ouvrir`). Une ligne mal déclarée
(identifiant vide ou en double, ou déjà dans le menu du socle) arrête le lancement avec son explication.

### Un journal d'ancienne version, dans un autre format

Avant l'accord d'installer, le socle n'écrit rien au journal ; dès l'accord, il y note l'installation, avant toute
préparation ou reprise de l'appli. Un journal que le socle ne sait pas lire est alors gardé sous
`journal.illisible.json` et le journal repart de zéro. De même, un `reglages.json` d'ancienne version est copié dans
`sauvegardes\` à la première écriture du socle, puis perd les clés qu'il ne connaît pas. Une appli qui garde le dossier
de données de son ancienne version convertit donc les deux avant :

```rust
fn convertir(dossier: &Dossier) -> Result<(), String> {
    // Déjà au format du socle, ou dossier neuf : rien à faire.
    let Some(anciens) = anciens_formats::lire(dossier)? else {
        return Ok(());
    };
    anciens.remplacer(dossier)
}

Appli::new(contexte, commandes).avant_ecriture(convertir)
```

- Le socle l'appelle une fois par lancement, juste avant sa première écriture, dossier de données prêt : quand l'appli
  s'ouvre, et quand l'utilisateur accepte l'installation. L'appli n'a plus à deviner dans `main` si l'installation sera
  proposée, ni à calculer le dossier de données.
- Il se rejoue à chaque lancement qui ouvre l'appli, et deux lancements au même instant peuvent le jouer tous les deux :
  il reconnaît ce qui est déjà converti, et n'y touche plus. Au premier lancement de tous, le dossier est vide : il n'a
  rien à faire.
- Une erreur veut dire qu'il n'a rien changé : il prépare tout à côté, puis remplace. Le socle n'écrit alors rien non
  plus. Le lancement s'arrête en disant que les données d'une version précédente n'ont pas pu être préparées ; une
  installation acceptée échoue avec ce message, dans sa fenêtre, et « Installer » réessaie.
- Il n'est pas appelé quand l'installation est seulement proposée, quand l'exe est relancé alors que l'appli est
  ouverte, ni par `--quitter`, une copie élevée ou la fin d'une désinstallation, ni quand l'appli refuse de s'ouvrir
  (WebView2 absent, exe lancé depuis l'aperçu du zip). Ces lancements n'écrivent rien dans un journal que le socle ne
  sait pas lire : il reste en place, et leur ligne est perdue.

### Reprendre les données d'une ancienne version

`Appli::reprendre(ancien, reprendre)` le fait une seule fois, au premier lancement de l'appli installée : l'ancien
dossier est copié dans `sauvegardes\reprise-<date>\`, l'appli reprend depuis cette copie, et le bilan va au journal,
dans `sauvegardes\reprise.json` et dans l'assistant du premier lancement.

**Jamais deux fois.** Rejouée, la reprise écraserait ou doublerait des données neuves :

- Le témoin `sauvegardes\reprise.json` s'écrit avant l'appel de `reprendre`, puis se complète. S'il ne s'écrit pas, la
  reprise ne commence pas : l'appli s'ouvre sans les anciennes données, le dit, et réessaie au lancement suivant.
- Une trace va dans `reglages.json` (`donneesReprises`), et chaque enregistrement des réglages la garde : vider
  `sauvegardes\` ne rejoue rien. Le témoin et la trace se remettent l'un par l'autre à chaque lancement.
- Un témoin abîmé, ou tenu par un autre programme, ne vaut pas « pas faite ».
- Une reprise coupée en route (panne, PC éteint) n'est pas recommencée : rien ne dit ce qui avait déjà été repris. Au
  lancement suivant, une boîte et l'assistant disent qu'il peut manquer des données, et où est la copie de l'ancien
  dossier. À l'ouverture de session (`--silencieux`), aucune boîte ne se montre : le journal le note, et la boîte attend
  un lancement qui ouvre la fenêtre.
- Coupée plus tôt, pendant la copie de l'ancien dossier, elle repart de zéro au lancement suivant, qui retire d'abord la
  moitié de copie. Elle se reconnaît à sa marque, `.aria-copie-en-cours` : sans elle (la copie d'un socle d'avant, un
  dossier de l'appli), rien n'est retiré. Si l'ancien dossier n'est plus là, la moitié reste, et l'assistant le dit.
- Pour la rejouer pendant un essai, appli fermée : efface `sauvegardes\reprise.json` et passe `donneesReprises` à
  `false`, ou pars d'un dossier de données vide.

**Laisser des dossiers sur place.** La copie doublerait des modèles ou un moteur, et un seul fichier verrouillé dedans
reporterait toute la reprise. L'appli les nomme :

```rust
Appli::new(contexte, commandes)
    .reprendre(ancien_dossier, reprendre_les_donnees)
    .reprendre_sans(&["modeles", "moteurs"])
```

- Des noms seuls, à la racine de l'ancien dossier, sans tenir compte de la casse ; un dossier du même nom plus bas est
  copié. Un nom refusé (un chemin, `reglages.json`, `journal.json`) arrête le lancement avec son explication.
- Ce qui est laissé n'est ni copié ni modifié, et `reprendre` ne le trouve pas dans la copie. L'assistant et le journal le
  nomment parmi ce qui n'est pas repris (`« modeles » : laissé sur place, hors de la copie`).
- Hors de la fenêtre (un test, un outil) : `reprise::une_fois_sans`.

**Les liens ne se copient pas.** Un lien ou une jonction de l'ancien dossier (des modèles mis sur un autre disque) n'est
ni suivi, ni copié. L'assistant et le journal le nomment aussi, avec l'endroit où il mène
(`« data\modeles » : lien vers D:\Modeles, laissé sur place, hors de la copie`) : dix au plus, les plus proches de la
racine d'abord, puis le nombre des autres.

**Convertir ses données soi-même.** Une appli qui ne passe pas par `Appli::reprendre` note ce qu'elle a fait ; sans ce
témoin, « Ranger l'ancienne version » ne se propose jamais :

```rust
use aria_coeur::reprise::{self, Bilan};

// À chaque lancement, une fois la conversion réussie : seule la première fois compte.
let bilan = Bilan {
    repris: vec![r"journal.json converti, original gardé dans sauvegardes\journal-ancien.json".to_owned()],
    ..Bilan::default()
};
if let Err(e) = reprise::noter(&dossier, bilan) {
    journal::consigner(&dossier, "reprise", &format!("à noter au prochain lancement : {e}"));
}
```

- `noter` écrit le témoin et le journal, sans rien copier : c'est à l'appli de copier l'original avant de le convertir,
  et de dire dans `non_repris` ce qu'elle n'a pas pu reprendre.
- Elle rend `Ok(None)` si une reprise était déjà notée, et une erreur si le témoin ne s'écrit ou ne s'ouvre pas.
- `copie`, si l'appli le remplit, est le dossier où elle a gardé les originaux : l'assistant du premier lancement montre
  alors le bilan.
- Elle remplace `Appli::reprendre` : une fois le témoin écrit, celle-ci ne reprend plus rien.

### Ranger l'ancienne version

Après la reprise des données (`Appli::reprendre` ou `reprise::noter`), l'ancienne version a souvent laissé son exe et
ses fichiers à la racine du dossier de données, un dossier ailleurs (un cache dans `%LOCALAPPDATA%`) et une entrée de
démarrage avec Windows sous un autre nom que celui de l'appli. L'appli les déclare ; le socle ne range rien de lui-même.

```rust
use aria_coeur::ancienne_version::Restes;

Appli::new(contexte, commandes)
    .reprendre(ancien_dossier, reprendre_les_donnees)
    .ancienne_version(Restes {
        // Des noms seuls, à la racine du dossier de données.
        dans_le_dossier: vec!["Aria-Vault.exe".into(), "config.json".into(), "certificats".into()],
        // Des chemins complets, hors du dossier de données.
        ailleurs: vec![PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AriaVault")],
        // Les entrées de `Run` sous un autre nom ; celle au nom de l'appli est reprise par l'exe installé.
        demarrage: vec![],
    })
```

Une phrase que le socle ne peut pas deviner (l'ancienne version ne se lancera plus, une fonction attend encore d'être
reprise) se dit avant le rangement, dans le dialogue : `.avertir_ancienne_version("…")`.

**Garder le démarrage avec Windows.** Quand la nouvelle version s'installe à la même place que l'ancienne, l'entrée de
celle-ci (« Aria Studio ») lance déjà l'exe installé (« Aria-Studio ») : la retirer ferait perdre le démarrage que
l'utilisateur avait choisi. `.reprendre_demarrage()` la fait passer au nom de l'appli, activée ou désactivée comme elle
l'était :

- seulement une entrée déclarée dans `demarrage` et qui lance l'exe installé ; une entrée qui lance l'ancien exe est
  retirée ;
- si l'appli a déjà la sienne, elle l'emporte, et l'ancienne est retirée ;
- l'ancienne ne part qu'une fois la nouvelle écrite et relue. Avant tout changement, `demarrage.json` note pour chaque
  entrée sa commande, son état (`etat`, celui de `StartupApproved`) et son nouveau nom (`repriseSous`) : de quoi revenir
  en arrière ;
- sans effet pour une appli qui n'est pas en arrière-plan, qui n'a pas de case pour couper ce démarrage, ni pour une
  appli élevée en permanence, dont le démarrage est une tâche planifiée : l'entrée est alors retirée.

L'aperçu, le bilan et le journal disent « repris au nom de l'appli ». Une phrase d'`avertir_ancienne_version` qui
annonçait la perte du démarrage devient fausse : elle se change en même temps. Hors de la fenêtre :
`ancienne_version::apercu_en_reprenant` et `ranger_en_reprenant`.

Restes vus sur les postes après une refonte : l'exe et le journal de l'ancienne version à la racine de son dossier,
son entrée de `Run`, et dans `AppData` son WebView (`Roaming\<Nom>.exe\EBWebView`), son installation
(`Local\Programs\<Nom>`) et son cache (`Local\<Nom>`). Une ancienne version qui n'est pas déclarée n'est jamais
rangée : son entrée de démarrage la relancerait à chaque ouverture de session, et son journal peut garder des secrets
en clair.

Une fois la reprise faite, la fenêtre propose d'elle-même le rangement à son ouverture, une seule fois (témoin
`cache\ancienne-version-proposee`) ; pas par-dessus l'assistant du premier lancement ni le dialogue de mise à jour :
ce sera alors au lancement suivant. Ensuite, les Paramètres montrent un panneau « Ancienne version » avec ce qui reste
et sa taille. Le rangement se fait avec l'accord de l'utilisateur : tout est déplacé dans `sauvegardes\ancienne-version-<date>\`, les
entrées de démarrage y sont notées (`demarrage.json`) puis retirées, et le bilan va au journal et dans
`rangement.json` ; si ce fichier ne s'écrit pas, le bilan le dit et le journal garde la liste de ce qui est rangé.
Rien ne se range tant qu'un processus tourne depuis un reste : le dialogue relit l'état à chaque ouverture, et
« Vérifier de nouveau » le relit sans le fermer. Un nom qui sortirait du dossier, ou
que le socle gère (`reglages.json`, `journal.json`, `sauvegardes`, `cache`, `secrets`, `programme`), est refusé.

**Rendre la place.** Ranger déplace, et ne libère rien. Tant qu'un rangement est dans les sauvegardes, le même panneau
propose « Effacer l'ancienne version », avec sa date et sa place ; le dialogue liste ce qui part et dit que c'est
définitif. L'appli n'a rien à écrire, et le bouton reste même si elle ne déclare plus d'ancienne version :

- seul un dossier que le socle a créé s'efface, reconnu à son nom exact dans `sauvegardes\` ; ni un lien, ni une autre
  sauvegarde ;
- rien ne s'efface tant qu'un processus tourne depuis ce dossier, ni si un de ses fichiers est ouvert : le dossier est
  d'abord renommé (`.effacement`), et Windows refuse ce renommage. Un exe ou une DLL chargé sans être vu arrête
  l'effacement en route : le dialogue montre ce qui reste, et le même bouton le reprend ;
- une appli élevée en permanence n'a pas ce bouton : elle n'efface rien dans un dossier que tout programme du compte
  peut modifier.

Une phrase d'`avertir_ancienne_version` qui demandait de supprimer le dossier à la main se change en même temps. Hors
de la fenêtre : `ancienne_version::conserves` et `effacer`.

### Les arguments d'une ancienne version

Les tâches planifiées d'une version d'avant le socle relancent l'exe avec leurs arguments, que le socle ne connaît pas :
une fenêtre s'ouvre à chaque ouverture de session. L'appli dit ce que chacun devient :

```rust
use aria_coeur::demarrage::ArgumentAncien;

Appli::new(contexte, commandes)
    // Comme `--silencieux` : l'icône seule, la fenêtre reste rangée.
    .argument_ancien("--tray", ArgumentAncien::Silencieux)
    // L'exe se termine sans rien faire.
    .argument_ancien("--limite-charge", ArgumentAncien::SansEffet)
```

La traduction passe avant toute lecture des arguments, et vaut aussi pour un second lancement pendant que l'appli est
ouverte. Les majuscules ne comptent pas. Au démarrage, `Silencieux` n'a d'effet que pour une appli en arrière-plan,
comme `--silencieux`. Un nom vide, sans tiret ou réservé au socle (`--quitter`, les copies élevées, la fin d'une
désinstallation) empêche l'appli de démarrer, avec son explication : elle le voit dès son premier essai.

### Tâches longues et écran « en cours »

Une opération qui peut durer se suit par une tâche (`fenetre::taches`). `commencer`, `avancer`, `annulee` et `finir`
servent à celle qui sait où elle en est ; `suivre` mène un travail d'un seul tenant, sans progression connue :

```rust
#[tauri::command(async)]
pub fn restaurer(app: AppHandle, sauvegarde: String) -> Result<(), String> {
    taches::suivre(&app, "Restauration du coffre", |tache| {
        tache.en_grand();
        tache.sans_annulation();
        remettre_le_coffre(&sauvegarde)
    })
}
```

- **`en_grand()`** : au bout d'une seconde, l'écran « en cours » couvre l'appli (contrat ; décision 0024). Sans lui, la
  tâche garde sa barre dans le panneau (`TacheEnCours`). Pour une opération que l'utilisateur attend, jamais pour un
  travail qui tourne pendant qu'il fait autre chose.
- **`lecture_seule()`** : l'opération ne modifie rien sur le PC, et l'écran le dit.
- **`sans_annulation()`** : elle ne sait pas, ou plus, s'arrêter en route ; « Annuler » disparaît, dans le panneau
  aussi, et le cœur refuse la demande. Une demande arrivée juste avant compte encore : relis `annulee()` avant le pas
  qui ne se défait pas.
- **À chaque lancement, et à tout moment** : la même fonction peut couvrir l'appli quand l'utilisateur la demande et
  rester discrète quand elle part seule, ou ne passer en grand qu'en route.
- **Rien à faire dans l'interface** : `Fenetre` montre l'écran, même pour une tâche lancée avant qu'elle s'ouvre. Un
  dialogue ouvert passe devant : celui qui lance l'opération se ferme en la lançant.
- **Un échec** se lit dans la carte, avec le texte que rend le travail : en français, il dit quoi faire et ne porte
  aucun secret.

### Mise à jour suivie et annulable

Toujours là, avec la fonction `fenetre`, sans rien à changer dans l'appli.

- Le téléchargement et sa vérification sont une tâche du socle, « Mise à jour X.Y.Z » : sa progression se voit dans le
  dialogue et dans la barre du haut. « Annuler » arrête le téléchargement tout de suite, même quand le serveur se tait ;
  cliqué pendant la décompression, il compte dès qu'elle finit. Il disparaît quand les fichiers de l'appli se
  remplacent.
- Un échec ou une annulation ne laisse rien : ni zip, ni extraction, et la version gardée avant cet essai est toujours
  là. Le dialogue redevient utilisable : recommencer, ou remettre à plus tard.
- Une mise à jour demandée et non installée (refus, échec, annulation) se note au Journal avec sa raison, sans adresse
  ni chemin complet.
- L'appli fermée pendant le téléchargement n'est pas mise à jour. Fermée pendant le remplacement de ses fichiers, elle
  attend qu'il finisse, quatre secondes au plus, et ne se rouvre pas : le lancement suivant ouvre la nouvelle version.
- Une page de l'appli qui appelle `installerMiseAJour()` reçoit une annulation comme un échec, avec son texte. Elle
  trouve la tâche dans `taches`, à son libellé, et l'arrête par `annulerTache`.
- Une appli élevée en permanence n'a ni progression ni « Annuler » : sa mise à jour se fait tout entière dans une copie
  élevée de l'exe.

### Mise à jour refusée quand l'appli est occupée

Toujours là, avec la fonction `fenetre`. Une appli qui ne doit pas se mettre à jour pendant une partie, un calcul ou un
banc d'essai le dit au socle :

```rust
Appli::new(…).empecher_mise_a_jour(|app| {
    let partie = app.state::<Partie>();
    partie.en_cours().then(|| "une partie est en cours : termine-la ou sauvegarde-la d'abord".to_owned())
})
```

- `empecher_mise_a_jour(occupee)`, où `occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static` rend
  `Some(raison)` quand la mise à jour doit attendre, `None` sinon.
- `socle_installer_mise_a_jour` la demande avant le téléchargement, puis de nouveau juste avant de remplacer l'exe (le zip
  téléchargé est alors effacé). Le dialogue de mise à jour montre « mise à jour impossible pour l'instant :
  <raison> » ; rien n'a changé, et l'utilisateur réessaie quand l'appli a fini.
- Sans fonction enregistrée, la mise à jour s'installe dès que l'utilisateur la demande, comme avant.

Un travail peut encore démarrer après la seconde question, pendant que l'exe se remplace, et se perdre à la relance. Une
appli qui a une file la ferme à ce moment-là :

```rust
Appli::new(…).pendant_mise_a_jour(|app| app.state::<File>().suspendre("Aria se met à jour"))
```

- `pendant_mise_a_jour(suspendre)`, où `suspendre: impl Fn(&AppHandle) -> Result<R, String> + Send + Sync + 'static`, est
  appelée une fois, après la seconde question, juste avant de remplacer l'exe. Une appli élevée en permanence, dont la
  copie élevée remplace l'exe, la reçoit juste avant la relance.
- Ce qu'elle rend (`R: Send + 'static`) vit jusqu'à l'arrêt de l'appli. Si la mise à jour échoue ou s'annule, il
  disparaît : son `Drop` rouvre la file.
- `Err(raison)` refuse la mise à jour, avec le même message qu'`empecher_mise_a_jour` : l'appli peut vérifier et fermer sa
  file d'un seul geste.

### Diagnostic d'une appli aux réglages privés

Le diagnostic recopie les réglages et les 50 dernières lignes du journal. Une appli dont les réglages propres disent
quelque chose de l'utilisateur (des mots, des phrases, des favoris, des chemins) le déclare :
`.diagnostic_sans_reglages_propres()`. Le diagnostic n'en donne alors que les noms, et masque les lignes « réglages » du
journal qui en citent les valeurs. Les autres lignes du journal sont recopiées telles quelles. Une seule exception,
dans toutes les applis : le chemin d'un fichier noté par un socle jusqu'à la 2.20.0 est masqué.

### Titre d'une sauvegarde

Des fichiers rangés sous un numéro (`conversations\2.json`) donnent des sauvegardes que rien ne distingue. L'appli dit
comment lire leur titre, et la page « Journal » le montre au-dessus du nom de la copie et dans le dialogue de
restauration :

```rust
.titre_de_sauvegarde(|origine, contenu| {
    // `origine` : le fichier d'où vient la copie, tel qu'il s'affiche. Un autre fichier de l'appli n'a pas de titre.
    if origine.parent()?.file_name()? != "conversations" {
        return None;
    }
    serde_json::from_slice::<Conversation>(contenu).ok()?.titre
})
```

Rien n'est ajouté aux sauvegardes : les copies déjà faites ont leur titre elles aussi, même quand l'original est
supprimé. Il se montre sur une ligne, coupé à 120 caractères, et ne va ni au journal ni dans le diagnostic
(décision 0022). La fonction reçoit les copies de 8 Mo au plus, jusqu'à 64 Mo en tout à chaque ouverture de la page, la
plus récente d'abord ; les autres gardent leur seul nom.

### Un registre abîmé, ou tenu par un autre programme

Le journal, l'origine des sauvegardes (`sauvegardes\index.json`) et les récents se réécrivent en entier à chaque ajout.
Seul un fichier absent compte comme vide. Tenu par un autre programme (antivirus, synchronisation), le registre est relu
pendant 200 ms au plus, puis laissé tel quel : la ligne du moment se perd, pas les autres. Abîmé, `index.json` est gardé
une fois sous `index.illisible.json`, comme le journal ; les copies restent, sans leur origine. `sauvegardes::lister` ne
rend que des copies, jamais ce que le socle pose dans `sauvegardes\` pour lui-même.

`reglages.json` et les registres du dossier commun (`usage.json`, `carte-graphique.json`) suivent la même règle, mais leur
écriture dit son échec : `Reglages::modifier`, `moteurs::declarer_moteur` ou `carte_graphique::declarer` rendent une erreur
plutôt que d'écrire des valeurs d'usine par-dessus les vraies, ou d'effacer ce que les autres applis ont déclaré. Tant que
`usage.json` ne se lit pas, `moteurs::effacer` demande la confirmation : on ne sait pas qui se sert du moteur.

### Fenêtre vide

L'interface de la fenêtre principale s'annonce au cœur quand `Fenetre` est montée (commande `socle_interface_montee`, ligne
« interface montée » au journal). Sans ce signal 30 s après l'ouverture de la fenêtre, le cœur note un « plantage »
au journal et ouvre une boîte de Windows : une dépendance qui échoue au chargement ne laisse plus une fenêtre vide
sans un mot. Fermer cette fenêtre arrête alors l'appli, même celle qui sert en arrière-plan : sans interface, le menu de
son icône est vide lui aussi, et « Quitter » n'est nulle part. `tools\tester-squelettes.ps1` attend « interface montée »
de l'exe compilé.

Ensuite, les erreurs JavaScript et les promesses rejetées sans traitement vont au journal (genre « interface », cinq par
lancement). Ce que la politique de sécurité de la fenêtre (CSP) refuse ne lève aucune erreur : un style écrit en dur, une
image ou une police venue d'Internet manque à l'écran sans un mot. Le journal le dit aussi, deux refus différents au plus
par lancement : la règle, l'hôte seul, et le fichier de l'appli en cause.

Une page dont l'affichage échoue (deux éléments de même clé dans un `{#each}`, une valeur absente lue dans le gabarit) est
remplacée par un message qui la nomme, avec « Recharger la page » ; le menu et les autres pages marchent toujours, et
l'erreur va au journal comme les autres. L'appli n'a rien à écrire. Une erreur dans un gestionnaire de clic ou une promesse
n'arrête pas la page : elle va seulement au journal.

Piège connu : `freezePrototype` (gardé à `true` dans `tauri.conf.json`) gèle les prototypes de JavaScript ; une
bibliothèque qui y écrit (`o.toString = …`, cas de `@xterm/xterm` 6 dans Aria Pilote) échoue au chargement. On ne
retire pas la protection : l'appli corrige côté interface, avant le chargement de la bibliothèque.

### Fermer l'appli de l'extérieur

`Aria-<Nom>.exe --quitter` ferme l'appli déjà ouverte, comme « Quitter » : l'instance unique lui transmet la demande,
et le journal note « fermeture demandée par --quitter ». Sans appli ouverte, ce lancement s'arrête seul, sans fenêtre
ni installation ni reprise (« aucune appli ouverte à fermer » au journal). Pour un script, une installation ou un
essai, qui n'avaient jusqu'ici que l'arrêt forcé du processus. `tools\tester-squelettes.ps1` l'essaie sur l'exe
compilé.

L'instance unique suit le dossier de données : lancée dans un autre profil (`USERPROFILE` changé, comme le font
`tools\essai-profil.ps1` et `tools\connexions.ps1`), l'appli tourne à côté de celle que tu utilises, et `--quitter` ne
ferme que celle du même profil. L'icône de notification et les raccourcis clavier globaux restent communs à la session de
Windows : deux icônes se montrent, et un raccourci déjà pris par l'une est annoncé pris à l'autre.

### Remettre les choses en place avant de quitter

Toujours là, avec la fonction `fenetre`. Une appli qui a changé quelque chose hors d'elle (un réglage de la carte
graphique, des ventilateurs) ou lancé un moteur le défait ici, sans poser de greffon Tauri sur `RunEvent::Exit` :

```rust
Appli::new(…).avant_de_quitter(|app| app.state::<Ventilation>().rendre_au_pilote())
```

- **Quand** : « Quitter », `--quitter`, la croix d'une appli sans arrière-plan, la désinstallation, la fin de la session de
  Windows, et une mise à jour, avant que la nouvelle version se lance : elle ne trouve pas l'ancienne en train de défaire
  ce qu'elle vient de régler. Une fois par arrêt. Jamais pendant la proposition d'installation, ni quand la croix range
  l'appli dans son icône.
- **Quatre secondes** : la fenêtre disparaît, puis l'arrêt attend le rappel, quatre secondes au plus (Windows en donne cinq
  à la fermeture de la session). Au-delà, l'appli s'arrête quand même, et le journal le dit. Relancer l'exe pendant ce
  temps n'ouvre rien : il trouve encore l'ancienne. Fais court.
- **Limites** : il tourne hors du fil de l'interface, qui l'attend ; il ne touche donc pas à la fenêtre. Il peut attendre un
  fil de l'appli qui finit sa tâche (`taches`) ou change l'icône (`icone::changer`). Il supporte d'être rejoué, si la
  relance d'une mise à jour échoue. Un plantage, un arrêt forcé ou une coupure de courant ne le jouent pas : ce qui doit
  être défait l'est aussi au lancement suivant, comme les [réglages de Windows à rendre](#réglages-de-windows-à-rendre).

### Arrêter un moteur avec l'appli

Toujours là, sans fonction à activer. Sous Windows, un programme survit à celui qui l'a lancé : un moteur local resterait
seul, avec sa mémoire et son port, après la fermeture de l'appli. Attache-le juste après l'avoir lancé :

```rust
let moteur = std::process::Command::new(exe).args(arguments).spawn()?;
if let Err(raison) = aria_coeur::enfants::attacher(&moteur) {
    journal::consigner(&dossier, "moteur", &raison);
}
```

- **Quand** : il s'arrête avec l'appli, quelle que soit sa fin : la croix, « Quitter », une mise à jour, un plantage ou le
  Gestionnaire des tâches. Les programmes qu'il lance après avoir été attaché s'arrêtent avec lui.
- **Net** : Windows l'arrête sans le prévenir. Un moteur qui doit ranger avant de finir se ferme d'abord dans
  [`avant_de_quitter`](#remettre-les-choses-en-place-avant-de-quitter), et l'attache sert de filet.
- **Rien d'office** : n'attache que ce qui doit finir avec l'appli. La nouvelle version d'une mise à jour, la copie qui
  finit une désinstallation et l'Explorateur lui survivent, comme avant.

### Connexions de WebView2

WebView2 est un navigateur de Microsoft : il peut contacter ses serveurs sans que l'appli le demande. Le socle coupe ce
que l'appli peut couper par une API que Microsoft documente, sans argument de navigateur, que Microsoft déconseille en
production :

- SmartScreen, dans chaque fenêtre, celles du socle comme celles de l'appli (`src/fenetre/webview2.rs`,
  `IsReputationCheckingRequired`) ; un échec se note au journal (genre « webview2 ») ;
- le correcteur orthographique du navigateur : `spellcheck="false"` sur `<html>` dans `interface/index.html` du
  squelette, hérité par tous les champs. Un champ qui veut le correcteur le redemande (`spellcheck="true"`), et l'appli
  l'annonce dans « Connexions sortantes » de sa fiche.

Restent hors de portée de l'appli : les données de diagnostic que Windows autorise, le service de configuration
d'Edge, les rapports de plantage. `tools\connexions.ps1` relève les connexions de l'exe et de ses processus WebView2 sur
un profil jetable, pour le vérifier avant une release.

### Touches retenues par WebView2

Quand un lecteur d'écran actionne un bouton, Windows donne parfois les touches à une fenêtre interne de WebView2 : la
page n'entend plus ni Échap, ni Entrée, ni Tab, jusqu'au prochain clic. Le socle s'en aperçoit et rend les touches à la
page, dans chaque fenêtre, sans changer l'élément choisi (`src/fenetre/touches.rs`). L'appli n'a rien à faire ; un
abonnement refusé par Windows se note au journal (genre « webview2 »).

### Les commandes du socle

`src/fenetre/liste.rs` les liste. `build.rs` les publie à l'appli (`DEP_ARIA_COEUR_COMMANDES`), qui les autorise avec
les siennes ; les capacités des fenêtres du socle (`src/fenetre/capacite-*.json`) sont ajoutées au lancement. Une
commande ajoutée au socle s'ajoute dans `liste.rs`, dans `commandes_du_socle` (`src/fenetre/mod.rs`) et dans la
capacité de sa fenêtre ; les tests vérifient que les trois se suivent.

Le nom d'une commande du socle commence par `socle_` (`#[tauri::command(rename = "socle_identite")]` sur la fonction
`identite`) : le socle répond avant l'appli, et une commande d'appli de même nom ne serait plus jamais appelée. Une appli
ne prend donc jamais ce préfixe. Son interface n'a rien à savoir de ces noms : elle passe par les fonctions du paquet
`aria-interface`, qui se monte toujours avec la crate.

## Paquet `aria-interface`

Le thème, les polices, les composants (`Bouton`, `Case`, `MenuDeroulant`, `Panneau`, `SousOnglets`, `CarteChoix`,
`Dialogue`, `Jauge`, `TacheEnCours`…), la fenêtre principale (`Fenetre`), les dialogues (mise à jour, désinstallation,
assistant), le Journal (avec les sauvegardes à restaurer), les Paramètres, la proposition d'installation et le menu de
l'icône.
L'appli monte sa vue par `demarrer(App)`.

### Menu déroulant

Un bouton qui ouvre une courte liste de choix sous lui, ou au-dessus près du bas de la fenêtre : un seul « Exporter »
pour plusieurs formats, un dossier parmi les récents. Un choix pas encore possible reste visible, grisé.

```svelte
<MenuDeroulant
  libelle="Exporter"
  choix={[
    { id: 'markdown', libelle: 'Markdown (.md)' },
    { id: 'pdf', libelle: 'Document PDF (.pdf)', desactive: !pret },
  ]}
  surChoix={(format) => exporter(format)}
/>
```

Il suit le menu de Windows au clavier (Entrée, Espace ou flèches pour ouvrir, flèches, Début et Fin pour se déplacer,
Échap pour fermer en rendant le focus au bouton). La liste passe dans la couche du dessus : le cadre d'un panneau ne
la rogne pas ; un défilement ou un changement de taille de la fenêtre la ferme.

### Focus après un dialogue

À la fermeture d'un `Dialogue` ou de l'écran « en cours », le focus revient à l'élément qui l'avait, une image plus tard
(`src/focus.ts`). Rendu tout de suite, il ne serait pas annoncé aux lecteurs d'écran : le Narrateur resterait sur le
dialogue disparu, et Entrée n'agirait plus. Une appli qui place elle-même le focus au moment de la fermeture garde la
main : le socle ne le reprend pas. Un test qui relit le focus juste après la fermeture attend donc un instant.

### Ce que reçoit une page

Le snippet `contenu(page, outils)` de `Fenetre` donne à chaque page de l'appli ses `Outils` : `identite`,
`reglages`, `signaler(texte, erreur?)` pour la ligne d'état, et `ouvrir(page)`, qui ouvre une autre page du menu
comme un clic dans le menu latéral (une carte de l'accueil qui mène à sa page, un lien vers « parametres »). `ouvrir`
rend `false` sans rien changer si la page n'est pas dans le menu. Le message de la ligne d'état reste à la page où il
a été donné : changer de page l'efface. Sur une page qui défile, il reste en vue en bas de la zone.

```svelte
<Bouton onclick={() => outils.ouvrir('https')}>Régler le HTTPS</Bouton>
```

Le banc de rendu, `npm run rendu` dans `socle/interface`, monte la fenêtre avec des données factices dans Edge (Chrome
hors de Windows, ou le navigateur de `ARIA_NAVIGATEUR`) à cinq tailles, de 900 × 600 à 2560 × 1440, sur l'Accueil, le
Journal et les Paramètres, puis avec une tâche longue en cours (`?menu&tache`). Il échoue si quelque chose déborde sur
le côté, si le chemin ou une pastille passe sur deux lignes, si une pastille passe sous les boutons de la fenêtre ou
si le chemin n'a plus sa place, si une case se sépare de son texte, si les boutons d'un raccourci se décalent, ou si
un point de la bande du haut ne déplace pas la fenêtre. Il joue ensuite des gestes (`gestes.mjs`) : une commande que
le cœur refuse depuis un dialogue, une réponse qui a changé depuis l'ouverture, une mise à jour suivie puis annulée,
l'écran « en cours » du début à l'échec, deux éléments du même nom. Il ouvre enfin les deux petites fenêtres du socle à
leur taille réelle (`petites.mjs`), le menu de l'icône et la proposition d'installation, chargées puis en échec. Les
photos vont dans `rendu/captures/` ; la CI les joint au job `squelettes`. Le dossier `rendu/` ne fait pas partie du
paquet.

### Page large

Les pages tiennent dans 1100 px. Une page de travail qui a besoin de largeur le dit dans sa famille,
`{ id: 'editeur', titre: 'Éditeur', large: true }` : elle va jusqu'à 1760 px. Une page qui doit prendre toute la
largeur de la zone, même sur un très grand écran, se déclare `pleine: true` (elle l'emporte sur `large`). La largeur
utile reste à vérifier par l'appli à 900 × 600, où ces pages sont aussi étroites que les autres.

Une page qui doit remplir la hauteur de la fenêtre au lieu de défiler (un éditeur) se déclare `pleineHauteur: true`,
seule ou avec `large` ou `pleine`. Un `Panneau etire` ou une `ZoneDepot etire` y prend toute la hauteur qui reste, et
la donne à son dernier élément (la zone de texte). Ils gardent une hauteur plancher (220 px et 280 px) : fenêtre trop
basse, c'est la page qui défile. Un bloc de l'appli posé entre la page et eux ne porte pas `min-height: 0`, qui
annulerait ce plancher.

Pour rendre encore de la place au contenu, `serree: true` réduit les marges et les écarts de la page, et
`<Panneau titre="Document" titreCache>` ne montre plus son titre quand un onglet le dit déjà ; les lecteurs d'écran le
lisent toujours. Dans un volet étroit, `<SousOnglets {onglets} bind:actif serree />` réduit les marges des onglets : six
tiennent sur deux rangées dans 360 px. Au clavier, Tab s'arrête sur l'onglet ouvert, et les flèches, Début et Fin en
ouvrent un autre.

```svelte
<ZoneDepot texte="Dépose ton document ici" deposer={ouvrir} etire>
  <Panneau titre="Texte" etire>
    <textarea bind:value={texte}></textarea>
  </Panneau>
</ZoneDepot>
```

Plus besoin de viser les classes internes du socle (`.page`, `.zone`, `.dedans`) : elles peuvent changer d'une version
à l'autre. Un `Panneau` étiré par une grille remplit aussi sa hauteur, sans bande du liseré sous un contenu plus court.

### Réglages de l'appli dans les Paramètres

Les réglages propres à l'appli se posent dans la page Paramètres, avant « Assistant », par le snippet `parametres` de
`Fenetre`. Leurs valeurs vivent sous la clé `appli` de `reglages.json` ; `ecrire` les range et enregistre tout, et la
ligne d'état le dit.

```svelte
{#snippet mesReglages(reglages: ReglagesAppli)}
  <Panneau titre="Éditeur">
    <label>
      Taille du texte
      <select
        value={String(reglages.lire('taille') ?? 14)}
        onchange={(e) => reglages.ecrire('taille', Number(e.currentTarget.value))}
      >
        <option value="12">12</option>
        <option value="14">14</option>
        <option value="16">16</option>
      </select>
    </label>
  </Panneau>
{/snippet}

<Fenetre {logo} {familles} parametres={mesReglages}>
```

`lire` rend `unknown` : la valeur vient d'un fichier, elle se vérifie avant usage (une valeur absente ou inattendue
reprend sa valeur par défaut). Côté Rust, l'appli relit les mêmes valeurs dans `Reglages::appli`.

Une case à cocher s'écrit avec `Case`, la même que dans les Paramètres du socle : son texte se replie à côté d'elle,
jamais dessous. `aide` ajoute une phrase sous le libellé, qu'un lecteur d'écran dit après lui, et `desactive` la grise.

```svelte
<Case
  cochee={reglages.lire('grille') === true}
  onchange={(cochee) => reglages.ecrire('grille', cochee)}
  aide="Visible à l'écran, jamais dans un document exporté."
>
  Afficher la grille
</Case>
```

Pour un état qui vit dans la page, `<Case bind:cochee={enBoucle}>En boucle</Case>` ; quand l'action peut être refusée,
`onchange` relit l'état réel et la case y revient.

La fenêtre n'écrit que ce qu'elle a changé depuis sa lecture (`socle_enregistrer_reglages` reçoit les réglages lus) : une
appli qui modifie `reglages.json` de son côté, par ses commandes, ne voit pas ses changements écrasés. Une valeur changée
à la fois par la fenêtre et par l'appli prend celle de la fenêtre. La fenêtre, elle, ne les relit qu'à son ouverture.

Pour changer un réglage depuis Rust, l'appli passe par `Reglages::modifier(&dossier, |reglages| …)` : il lit, change et
écrit d'un seul tenant, et une écriture en même temps (une commande `async` et une case cochée dans les Paramètres)
attend son tour au lieu d'effacer le changement de l'autre. `Reglages::charger` suivi de `enregistrer` laisse, lui, passer
une écriture entre les deux.

`reglages.de_l_appli::<MesReglages>()` rend les réglages de l'appli dans une structure à elle, et `regler_l_appli` les
remet en place. Chaque champ doit y avoir sa valeur par défaut (`#[serde(default)]` sur la structure) : une valeur
illisible prend alors la sienne sans emporter les autres, et le fichier est copié dans `sauvegardes\` avant qu'elle soit
remplacée. `regler_l_appli` remplace tout : un champ `#[serde(flatten)] autres: Map<String, Value>` garde les clés que
la structure ne connaît pas. Au premier niveau du fichier, le socle garde lui-même celles d'une version plus récente.

### Page d'ouverture et assistant de l'appli

La fenêtre s'ouvre sur la première page des familles de l'appli ; `accueil="plateau"` en choisit une autre. Une appli
qui a son propre assistant de premier lancement (installer un moteur, par exemple) le donne à `Fenetre` : le socle
n'ouvre plus le sien, « Revoir l'assistant » appelle le sien, et la proposition de ranger l'ancienne version attend
qu'il soit vu.

```svelte
<Fenetre {logo} {familles} accueil="plateau" ouvrirAssistant={() => (assistant = true)}>
```

L'appli ouvre elle-même son assistant au premier lancement et pose `assistantVu` quand il est terminé.

### Pastille remplie et « Vérifier maintenant »

Une pastille d'état peut montrer une part de ce qu'elle suit : `remplissage`, de 0 à 1 (la mémoire d'une carte
graphique), teinte son fond. Deux pastilles du même nom se montrent toutes les deux ; un `id` facultatif les distingue
quand l'une peut partir avant l'autre (deux téléchargements), et chaque tâche longue a déjà le sien. Les Paramètres ont
un bouton « Vérifier maintenant », qui cherche une version à la demande de l'utilisateur, que la recherche automatique
soit cochée ou non.

### Appli à une seule page

Une appli qui n'a qu'une page de travail (un éditeur) peut la cacher du menu latéral, où la famille « Travail » ne
servirait à rien : elle donne à `Fenetre` le texte du bouton qui y ramène.

```svelte
<Fenetre {logo} {familles} retour="Retour à l'éditeur">
```

La page reste celle qui s'ouvre au lancement, et le chemin du haut garde sa famille. Le Journal et les Paramètres ont
en haut le bouton de retour. Avec plusieurs pages de travail, `retour` est sans effet.

### Retirer à la désinstallation ce que l'appli a posé

Le socle retire ce qu'il a posé lui-même : démarrage avec Windows, raccourci du Bureau, associations de fichiers,
inscription aux notifications, `programme\`. Ce que l'appli pose d'autre (règle du pare-feu, tâche planifiée, clé du
registre, certificat), elle le déclare, une étape par chose :

```rust
Appli::new(contexte, commandes)
    .a_la_desinstallation("La règle du pare-feu", |app| retirer_la_regle(app))
```

La fonction est `Fn(&AppHandle) -> Result<String, String>` : ce qu'elle a fait (« retirée », « aucune règle ») ou
pourquoi ce n'est pas fait, repris dans le bilan du dialogue et au journal. Le dialogue annonce chaque étape avant de
désinstaller. Une étape qui échoue n'arrête pas les autres ; deux étapes ne portent pas le même nom, sans quoi l'appli refuse de
démarrer. La fonction ne défait que ce que l'appli a posé elle-même,
et supporte d'être rejouée : l'utilisateur peut désinstaller deux fois, ou refuser l'accord de Windows. Elle peut
demander une opération élevée (`droits::demander_eleve` ou `droits::executer_eleve`).

### Dire ce que contient le dossier de données

« Supprimer aussi mes données » ne se défait pas : le dialogue « Désinstaller » dit ce qui part. De lui-même, il cite
les réglages, le journal, les sauvegardes et les secrets. Une appli qui range autre chose dans son dossier (des campagnes,
des conversations) le déclare côté Rust, dans les mots de l'utilisateur :

```rust
Appli::new(contexte, commandes)
    .contenu_des_donnees(&["campagnes", "personnages"])
```

Le dialogue écrit alors « campagnes, personnages, réglages, journal, sauvegardes et secrets », case cochée ou non. Une
chose par texte, sans virgule ni point final ; un texte refusé arrête le lancement avec son explication. Un dossier que
l'effacement garde n'a pas sa place ici : il se déclare comme ci-dessous.

### Ouvrir le dossier de données

Le panneau « Installation » des Paramètres a son bouton « Ouvrir le dossier des données ». Une appli qui le propose aussi
ailleurs (une page qui liste des fichiers de l'utilisateur) appelle la même fonction du paquet, sans écrire de commande :

```svelte
<Bouton onclick={() => ouvrirDonnees().catch((e) => outils.signaler(messageErreur(e), true))}>Ouvrir le dossier</Bouton>
```

Elle n'ouvre que ce dossier : elle ne prend aucun chemin.

### Garder des dossiers à l'effacement des données

« Désinstaller » avec « Supprimer aussi mes données » efface tout le dossier de données. Une appli qui y garde ce
qui doit survivre (l'ancienne version reprise sur place, des modèles de plusieurs gigaoctets) le déclare côté Rust :

```rust
Appli::new(contexte, commandes)
    .garder_a_l_effacement(&[("models", "les modèles de la version 0.27, 26 Go")])
```

Des noms seuls, à la racine du dossier de données ; ni `cache` (la copie de fin y tourne) ni `programme`. Un nom
refusé arrête le lancement avec son explication. Quand la case est cochée, le dialogue nomme ceux qui sont là et ce
qu'ils contiennent ; la copie de fin efface tout le reste, puis seulement `cache\`, et le journal dit ce qui a été gardé.
Case cochée ou non, le bilan les nomme encore : il ne conseille de supprimer le dossier de données entier que s'il n'y a
rien à garder. Écris donc ce que le dossier contient comme l'utilisateur doit le lire avant de faire le ménage lui-même.

Quand ces dossiers dépendent de ce que l'appli contient (un dossier de modèles choisi dans ses réglages),
`.garder_selon(fonction)` les calcule : `fn(&Dossier) -> Result<Vec<(String, String)>, String>`. La fonction est relue
à l'ouverture du dialogue, à la désinstallation et au moment d'effacer, y compris par la copie de fin : elle lit le
dossier de données, sans compter sur la fenêtre. Une erreur dit pourquoi rien ne doit être effacé ; le bilan la montre,
et ne conseille alors aucune suppression.

### Travailler seulement quand la fenêtre se voit

Fenêtre cachée, ce qui ne sert qu'à l'affichage s'arrête (contrat, « Sobriété »). `document.hidden` ne suffit pas : il
reste faux quand la fenêtre est réduite ou rangée dans l'icône. Le socle suit l'état réel pour toutes les pages, et le
connaît dès le départ, même pour une appli lancée à l'ouverture de session, fenêtre cachée.

Une lecture qui se répète passe par `repeterVisible` : elle part tout de suite, s'arrête fenêtre cachée, repart dès que
la fenêtre revient, et ne tourne jamais deux fois en même temps.

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { repeterVisible } from 'aria-interface';

  let carte = $state<Carte | null>(null);

  // Une seconde entre la fin d'une lecture et la suivante ; la répétition s'arrête avec la page.
  onMount(() =>
    repeterVisible(async () => {
      carte = await lireCarte();
    }, 1000),
  );
</script>
```

Une lecture qui échoue va au journal et n'arrête pas les suivantes. Pour autre chose qu'une répétition,
`visibilite.visible` se lit comme un état, dans le gabarit, un `$derived` ou un `$effect`. Les deux suivent la fenêtre
principale : une autre fenêtre de l'appli ne s'en sert pas.

### Motif du fond animé

Le fond animé dit ce que fait l'appli (contrat, « Fond animé ») : l'appli donne son motif à `Fenetre` par la prop
facultative `motif`, de type `MotifFond`. C'est une fonction qui dessine **un élément à un instant donné** ; elle ne
garde rien d'un appel à l'autre. Sans elle, des points traversent la zone, comme avant.

```svelte
<script lang="ts">
  import { Fenetre, type MotifFond } from 'aria-interface';

  // Un dé qui roule à travers la zone.
  const motif: MotifFond = ({ contexte, x, y, taille, avance, couleur, ratio, hasard }) => {
    const cote = taille * 4;
    contexte.translate(x, y);
    contexte.rotate(hasard.angle + hasard.sens * avance * Math.PI * 4);
    contexte.globalAlpha = 0.5;
    contexte.strokeStyle = couleur;
    contexte.lineWidth = ratio;
    contexte.strokeRect(-cote / 2, -cote / 2, cote, cote);
  };
</script>

<Fenetre {logo} {familles} {pastilles} {motif}>…</Fenetre>
```

Ce que reçoit le motif (`ElementFond`) :

| Champ | Ce que c'est |
| --- | --- |
| `contexte` | le contexte 2D du canvas, sauvé avant l'appel et restauré après |
| `x`, `y` | la position de l'élément, en pixels du canvas, sur sa traversée de gauche à droite |
| `taille` | la taille de l'élément, en pixels du canvas (de 1,5 à 3 pixels CSS, multipliés par `ratio`) |
| `avance` | son avancée dans le passage, de 0 (il part) à 1 (il sort) |
| `couleur` | cyan ou bleu de la palette (cyan sept fois sur dix) |
| `ratio` | pixels du canvas par pixel CSS (`devicePixelRatio`) |
| `largeur`, `hauteur` | la taille de la zone, en pixels du canvas, pour un motif qui trace son propre chemin |
| `hasard` | ce qui est tiré pour l'élément à chaque passage (`HasardElement`) : `ligne`, `retard`, `angle` (angle de départ, de 0 à 2π), `sens` (1 ou -1), et trois `valeurs` libres de 0 à 1 |

Un motif n'est appelé que pour les éléments qui passent. Ce qui doit rester en place (des repères, des portes) se
dessine par sa propriété facultative `decor`, appelée une fois par image avant les éléments, avec `contexte`,
`largeur`, `hauteur`, `ratio` et `couleurs` (`DecorFond`) :

```ts
motif.decor = ({ contexte, largeur, hauteur, ratio, couleurs }) => {
  contexte.globalAlpha = 0.3;
  contexte.strokeStyle = couleurs.bleu;
  contexte.lineWidth = ratio;
  contexte.strokeRect(largeur / 4, hauteur / 4, largeur / 2, hauteur / 2);
};
```

Le socle ne tire que du cyan et du bleu. Une autre couleur de l'appli (l'orange d'un élément qui se verrouille) se prend
dans `PALETTE`, jamais recopiée en dur : ce sont les couleurs de `theme.css`, sous le même nom (`--texte-2` devient
`texte2`), et un test du socle refuse le moindre écart. Elle sert à tout ce qui se dessine dans un canvas ; dans une page,
`var(--orange)` suffit.

```ts
import { PALETTE } from 'aria-interface';

contexte.strokeStyle = PALETTE.orange;
```

Les règles restent celles du socle (`src/fond.ts`), pour tous les motifs et leur décor : coupé si `fond.actif` est faux, une
image fixe (décor et éléments immobiles, sans boucle) si Windows demande moins d'animations, en pause fenêtre cachée, réduite ou rangée (le cœur l'annonce par l'événement
`visibilite` et la commande `socle_fenetre_affichee`, car WebView2 laisse `document.hidden` à faux), 30 images par seconde
au plus (`IMAGES_PAR_SECONDE`), durée d'un passage selon `fond.vitesse`, nombre
d'éléments entre `fond.minimum` et `fond.maximum`. Un motif qui lève une erreur arrête le fond, qui le dit une fois dans
la console.

Le nombre d'éléments au premier lancement est de 2 à 5. Une appli dont la fiche dit autre chose le donne côté Rust,
`Appli::new(contexte, commandes).fond_par_defaut(3, 6)` : seuls des réglages neufs le prennent, l'utilisateur le change
ensuite dans les Paramètres.

### Contenu de l'appli dans le menu latéral

Une appli qui a une liste de travail à garder sous la main (des conversations, des documents) la met dans le menu
latéral par le snippet facultatif `menu` de `Fenetre`. Il reçoit la page en cours et les outils, comme `contenu` :

```svelte
<Fenetre {logo} {familles} {pastilles} {motif}>
  {#snippet contenu(page, outils)}…{/snippet}
  {#snippet menu(page, outils)}
    {#each conversations as c (c.id)}
      <button class:choisie={page === 'conversation' && c.id === choisie} onclick={() => { choisie = c.id; outils.ouvrir('conversation'); }}>
        {c.titre}
      </button>
    {/each}
  {/snippet}
</Fenetre>
```

Le contenu vient sous les familles de l'appli et défile seul ; le menu s'élargit à 256 px, et la famille du socle
(Journal, Paramètres) descend en bas, sans titre. Sans `menu`, rien ne change. Le style des lignes est celui de
l'appli ; l'élément choisi se marque comme une entrée active (barre cyan à gauche).

## Changer le socle

Une PR dans le dépôt modèle, jamais dans une appli : une appli ne recopie ni ne modifie le code du socle. Une
fonction retirée est d'abord dépréciée dans une version mineure, puis retirée dans la version majeure suivante.

Une version publiée ne se reprend pas. Avant qu'elle ne sorte, chaque appli sur le socle (`docs/APPLIS.md`) passe donc
ses propres contrôles avec lui : types, tests et compilation de l'interface, clippy et tests du Rust. Le workflow
« Essai des applis » le fait sur la PR qui monte la version ou une dépendance du socle, et à la demande :
`gh workflow run "Essai des applis" --ref <branche>`. Son check n'est pas exigé pour fusionner : `publier.ps1` dit son
résultat avant le tag. `.\tools\essayer-appli.ps1 -Appli <clone>` essaie une seule appli sur ce poste, dans une copie
jetable ; `-Garder` la laisse, pour chercher la cause d'un échec. Un contrôle qui échouait déjà avec le socle épinglé se
dit, et ne compte pas.

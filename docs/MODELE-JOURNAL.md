# Journal du dépôt modèle

Fichier du dépôt modèle seulement : `init.ps1` le retire de l'appli créée.

Une section par version du modèle, la plus récente en haut. Chaque section dit ce qui a changé et, surtout, **ce qu'il
faut reporter dans les applis déjà créées** : `.\tools\verifier-socle.ps1` signale les fichiers du socle en retard,
mais pas les fichiers à marqueurs (workflows, README, fiche, squelette) ni les gestes à faire à la main.

## v2.25.0

Une version qui rend la place que prenait l'ancienne version d'une appli, et qui permet d'essayer une appli sans rien
afficher à l'écran. La PR « Monter le socle » suffit : aucune fonction publique n'est retirée, aucune permission n'est
à ajouter.

**Dans les applis qui ont rangé une ancienne version, sans rien changer :**

- **Effacer l'ancienne version** (#548, demandé par Aria-Plume) : « Ranger » la déplace dans les sauvegardes, et sa
  place n'était rendue qu'en supprimant le dossier à la main. Les Paramètres proposent maintenant de l'effacer, avec
  sa date et sa place. Le dialogue liste ce qui part et dit que c'est définitif. Seul un dossier créé par « Ranger »
  s'efface, jamais tant qu'un de ses programmes tourne ou qu'un de ses fichiers est ouvert. Dans l'essai d'Aria-Plume,
  le dossier de données passe de 497 à 22 Mo. Une appli élevée en permanence (Aria-Shield) n'a pas ce bouton :
  l'utilisateur supprime le dossier à la main, comme avant.

**Pour essayer une appli :**

- **Essai en sourdine** (#547, d'après Aria-Plume) : `tools\essai-sourdine.ps1` joue un essai sur un bureau de Windows
  invisible. Il ne prend ni l'écran, ni la souris, ni le clavier de la personne qui travaille à côté. Son aide dit ce
  qu'il ne prouve pas, dont le menu de l'icône de notification.

**Ce qui n'a pas été essayé** : un effacement coupé en route et le refus d'une appli élevée ne l'ont été que par les
tests, pas dans un exe. Le dialogue ne l'a pas été sous un lecteur d'écran. L'essai en sourdine ne l'a pas été avec
une appli élevée, ni une appli qui se sert de la carte graphique.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #547 | Essais : essai-sourdine.ps1 joue un essai sans rien afficher |
| #548 | Ancienne version : s'efface pour de bon, sur un second accord |

### À reporter dans les applis

**Socle et socle commun** : la PR « Monter le socle » porte tout, dont le contrat, la recette et
`tools\essai-sourdine.ps1`. Le workflow passe chaque mardi ; pour ne pas l'attendre, lance
`gh workflow run "Monter le socle" --ref main` dans l'appli. Si la PR reste `blocked` alors que ses checks lancés par le workflow sont verts,
`.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et la rouvre sous ton nom. Une appli plus
ancienne lit aussi les reports des versions qu'elle saute : au 27 décembre 2026, Aria-Atrium, Aria-Studio et
Aria-Vault sont en 2.24.0, Aria-Shield en 2.20.0, les autres en 2.23.0. La PR d'Aria-Shield ne peut pas s'ouvrir tant
qu'Actions n'a pas le droit d'en créer.

**Fichiers à marqueurs, à reporter à la main** :

- **README** d'une appli qui range une ancienne version : dire que les Paramètres l'effacent ensuite, sur un second
  accord. Celui d'Aria-Atrium dit que rien n'est supprimé : cela reste vrai du rangement seul.

**Code de l'appli** : rien d'obligatoire. Une phrase d'`avertir_ancienne_version` qui demande de supprimer le dossier
à la main se change en même temps. Au 27 décembre 2026, c'est le cas de la refonte d'Aria-Plume, et d'aucune appli
publiée.

## v2.24.0

Une version qui rend le clavier à ceux qui se servent d'un lecteur d'écran, et qui prévient d'une mise à jour les applis
qui restent en fond. Pour la crate, le paquet et les fichiers du socle commun, la PR « Monter le socle » suffit : aucune
fonction publique n'est retirée, aucune permission n'est à ajouter. Aria-Cockpit, Aria-Shield, Aria-Studio et
Aria-Vault, qui restent en fond, ont deux ou trois textes à reprendre à la main, dits plus bas.

**Dans toutes les applis, sans rien changer :**

- **Focus après un dialogue** (#544) : sous le Narrateur, une fois un dialogue ou l'écran « en cours » fermé, Entrée ne
  faisait plus rien, car Windows n'annonçait pas le retour au bouton. Le focus revient maintenant une image plus tard,
  et il est annoncé. Dans l'essai, rouvrir par Entrée après Échap passe de 0 fois sur 29 à 205 sur 205.
- **Échap après une réouverture rapide** (#544) : un nouvel appui n'est plus pris pour une touche restée enfoncée. Une
  touche vraiment tenue ne ferme toujours qu'une chose.
- **Touches retenues par WebView2** (#543, d'après Aria-Cockpit et Aria-Studio) : quand un lecteur d'écran actionne un
  bouton, une fenêtre interne de WebView2 garde parfois les touches, et la page n'entend plus Échap, Entrée ni Tab. Le
  socle les rend à la page, sans changer l'élément choisi.
- **Kit d'essais** (#535 et #538, signalé par Aria-Cockpit et Aria-Studio ; #543) : un clic perdu sur l'assistant se
  rejoue une fois et se note ; un Échap sans effet compte comme un échec, dit où allaient les touches et n'arrête plus
  la suite. `Appuyer` rend d'abord les touches à la page, ce qui sert aussi aux applis dont le socle est plus ancien.

**Dans les applis qui restent en fond** (`en_fond` dans leur identité) :

- **Mises à jour** (#541, demandé par Aria-Vault, décision 0025) : l'appli cherche une nouvelle version au lancement,
  puis une fois par jour. Avant, une appli rangée dans son icône pouvait tourner des jours sans rien proposer. Une
  recherche qui échoue se refait l'heure suivante. La même case coupe tout, son texte dit le rythme, et rien ne
  s'installe sans accord. Les autres applis ne cherchent qu'au lancement, comme avant.

**Ce qui n'a pas été essayé** : un autre lecteur d'écran que le Narrateur (NVDA, JAWS), et la recherche quotidienne sur
une vraie journée (l'essai a raccourci les délais). Une limite reste : sous le Narrateur, Échap pressé moins d'une
demi-seconde après l'arrivée de l'écran « en cours » se perd parfois (5 fois sur 102) ; un second appui le ferme.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #535 | Essais : un clic perdu ou un assistant qui revient n'arrête plus le passage |
| #536 | Journal : le test entre processus ne dépend plus de la vitesse de la machine |
| #538 | Essais : un Échap manqué garde ses preuves et n'arrête plus la suite |
| #541 | Mises à jour : une appli en fond cherche une fois par jour |
| #543 | Clavier : les touches retenues par WebView2 reviennent à la page |
| #544 | Dialogue : sous le Narrateur, le focus rendu est annoncé et Entrée agit de nouveau |
| #545 | Mises à jour : l'ancienne fonction de recherche reste, dépréciée |

### À reporter dans les applis

**Socle et socle commun** : la PR « Monter le socle » porte tout, dont le contrat, le guide, la recette et la décision
0025. Le workflow passe chaque mardi ; pour ne pas l'attendre, lance `gh workflow run "Monter le socle" --ref main` dans
l'appli. Si la PR reste `blocked` alors que ses checks lancés par le workflow sont verts,
`.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et la rouvre sous ton nom. Au 26 décembre 2026,
huit applis sont en 2.23.0. Aria-Shield est en 2.20.0 : elle lit aussi les reports des versions qu'elle saute, dont
`monter-socle.yml` (2.22.0), et sa PR ne peut pas s'ouvrir tant qu'Actions n'a pas le droit d'en créer.

**Fichiers à marqueurs, à reporter à la main**, dans les applis en fond seulement :

- **README**, section des mises à jour, après la phrase sur le lancement : « Si elle reste dans son icône près de
  l'horloge, elle regarde ensuite une fois par jour. » Celui d'Aria-Cockpit cite aussi le texte de la case, qui devient
  « Chercher une nouvelle version au lancement, puis une fois par jour ». Celui d'Aria-Studio parle de la recherche à
  deux endroits.
- **`docs/POLITIQUE-SIGNATURE.md`**, « Vie privée » (Aria-Cockpit, Aria-Shield et Aria-Vault ; Aria-Studio n'a pas ce
  fichier) : la requête part au lancement, puis une fois par jour ; même ajout dans le paragraphe anglais.
- **`docs/FICHE.md`** d'Aria-Studio, ligne `api.github.com` : le rythme et le texte de la case.

**Parcours d'essai** : Aria-Studio pose `$assistantRevient = $true` dans `tools\essai-bac-appli.ps1`, car son assistant
revient tant qu'il manque de quoi générer. Une appli qui juge elle-même la touche Échap peut passer par
`Fermer-ParEchap` (« Essayer une version » de `CONTRIBUTING.md`).

**Code de l'appli** : rien d'obligatoire. `fenetre::mise_a_jour::chercher_au_lancement` est dépréciée (#545) : le socle
lance lui-même la recherche, et aucune des neuf applis ne l'appelle. Un test qui relit le focus juste après la
fermeture d'un dialogue doit attendre un instant ; aucune appli n'en a au 26 décembre 2026.

## v2.23.0

Une version qui montre à l'utilisateur ce qui se taisait jusque-là : une page en panne se dit et se recharge, le journal
garde ses lignes pendant une mise à jour, et un moteur local s'arrête avec l'appli. La PR « Monter le socle »
suffit : aucune fonction publique n'est retirée, aucune permission n'est à ajouter, aucun fichier n'est à reporter à la
main.

**Dans toutes les applis, sans rien changer :**

- **Page en panne** (#527, signalé par Aria-JDR) : une page dont l'affichage échoue est remplacée par un message qui la
  nomme, avec « Recharger la page ». Le menu et les autres pages marchent toujours, et l'erreur va au journal. Avant, la
  page se vidait sans un mot.
- **Journal** (#530, signalé par Aria-Studio) : quand une mise à jour relance l'appli, l'ancienne et la nouvelle version
  attendent leur tour pour y écrire, dès que les deux versions ont ce correctif. L'attente s'arrête à une seconde, pour
  ne pas figer l'appli : sur un PC très ralenti, une ligne peut encore se perdre. La release publiée ne le dit pas.
- **Dossier des données** (#528, d'après Aria-JDR) : les Paramètres montrent son chemin et l'ouvrent dans l'Explorateur.
- **Champ de nombre** (#529, signalé par Aria-JDR) : celui qui a un texte d'aide est assez large pour le montrer, jusqu'à
  28 caractères. Les autres ne changent pas.
- **Kit d'essais** (#532, signalé par Aria-Atrium) : quand le contrôle de la touche Tab échoue, le bilan garde une photo
  et ce qui avait le focus, de quoi en trouver la cause.

**Au choix de l'appli**, avec leur mode d'emploi dans `socle/LISEZ-MOI.md` :

- **Moteur local** (#526, d'après Aria-JDR) : `aria_coeur::enfants::attacher` lie un programme à la vie de l'appli. Il
  s'arrête avec elle, même après un plantage ou un arrêt par le Gestionnaire des tâches.
- **Dossier des données ailleurs que dans les Paramètres** (#528) : `ouvrirDonnees()`, du paquet, l'ouvre depuis une page
  de l'appli.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #526 | Moteur local : un programme attaché s'arrête avec l'appli |
| #527 | Fenêtre : une page qui ne peut pas s'afficher le dit et se recharge |
| #528 | Paramètres : un bouton ouvre le dossier des données |
| #529 | Thème : un champ de nombre laisse la place à son texte d'aide |
| #530 | Journal : deux versions qui se croisent ne perdent plus de ligne |
| #532 | Essais : un contrôle de Tab manqué garde ses preuves |

### À reporter dans les applis

**Socle et socle commun** : la PR « Monter le socle » porte tout, dont `docs/RECETTE.md`. Le workflow passe chaque mardi ;
pour ne pas l'attendre, lance `gh workflow run "Monter le socle" --ref main` dans l'appli. Si la PR reste `blocked` alors
que ses checks lancés par le workflow sont verts, `.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme
et la rouvre sous ton nom. Une appli plus ancienne lit aussi les reports des versions qu'elle saute : au 25 décembre 2026,
Aria-Cockpit est en 2.21.0, Aria-Shield et Aria-Studio en 2.20.0.

**Code de l'appli** : rien d'obligatoire. À reprendre quand l'appli s'y prête :

- **Moteur attaché** : `enfants::attacher(&enfant)`, juste après `spawn`, remplace la copie que porte l'appli dans
  `appli/src/attache.rs` (Aria-JDR), `appli/src/moteur/processus.rs` (Aria-Vault), `appli/src/resolveur/mod.rs`
  (Aria-Shield) et `rattacher` d'`appli/src/chargement.rs` (Aria-Atrium, qui garde `rattacher_poignee` pour ce qu'elle
  lance sans la bibliothèque standard). La fonction `Win32_System_JobObjects` quitte `Cargo.toml` si rien d'autre ne s'en
  sert. Deux applis s'y prennent autrement, à regarder avant de remplacer : Aria-Studio attache par numéro de processus,
  et le job d'Aria-Etabli se ferme avec l'objet qui le tient, pas seulement avec l'appli.
- **Dossier des données** : dans Aria-JDR, `ouvrirDonnees` du paquet remplace la commande `ouvrir_donnees`, à retirer
  d'`appli/build.rs`, de `main.rs`, de la capacité et d'`api.ts`.
- **Champ de nombre** : dans Aria-JDR, la largeur posée sur celui de `NouvelleCampagne.svelte` peut partir.

**Recette** : la case « Moteur local » de `docs/RECETTE.md` demande aussi de fermer l'appli pendant que le moteur tourne,
puis de l'arrêter par le Gestionnaire des tâches : aucun processus ne reste.

## v2.22.0

Une version qui dit à l'utilisateur ce qu'il efface en désinstallant, tient la liste des licences à jour à chaque montée
et donne à toutes les applis le même essai dans Windows Sandbox. La PR « Monter le socle » suffit pour la crate, le
paquet et les fichiers du socle commun : aucune fonction publique n'est retirée, aucune permission n'est à ajouter. Un
workflow est à reporter à la main, dit plus bas.

**Dans toutes les applis, sans rien changer :**

- **Kit d'essais** (#513) : `.\tools\essai-bac.ps1 -Zip <zip> -Ancien <zip d'avant>` joue une version dans Windows
  Sandbox, de l'installation à la désinstallation, mise à jour comprise, et rend la liste des contrôles manqués. Il
  attend son tour quand une autre appli occupe le bac. Il a été essayé sur Aria-Atrium 1.1.0 et sur Aria-Cockpit 0.33.0,
  élevée en permanence.
- **Contribution et recette** (#510, signalé par Aria-Studio) : `CONTRIBUTING.md` et `docs/RECETTE.md` ne parlent plus
  de l'appli vide créée par `init.ps1` ; les commandes de dépannage trouvent seules le nom de l'appli.

**Une fois le workflow reporté :**

- **Licences** (#512) : « Monter le socle » régénère la liste des crates de `LICENCES-TIERS.txt` dans la même PR. Si
  elle ne peut pas l'être, la PR s'ouvre quand même et dit quoi faire. Le job qui lance cargo, npm et les scripts du
  dépôt n'a plus aucun droit d'écriture.

**Au choix de l'appli**, avec leur mode d'emploi dans `socle/LISEZ-MOI.md` :

- **Désinstallation** (#509, d'après Aria-JDR) : l'appli déclare ce qu'elle range dans son dossier de données, et le
  dialogue « Désinstaller » le nomme avant d'effacer.
- **Couleurs du thème** (#511, d'après Aria-Atrium, Aria-Cockpit, Aria-Shield et Aria-Vault) : `PALETTE` donne les
  couleurs de `theme.css` à ce qui se dessine dans un canvas, au lieu de les recopier.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #509 | Désinstallation : l'appli dit ce que contient son dossier de données |
| #510 | Textes communs : la contribution et la recette ne supposent plus l'appli vide |
| #511 | Fond animé : une appli prend les couleurs du thème au lieu de les recopier |
| #512 | Monter le socle : la liste des licences suit chaque montée |
| #513 | Essais : un kit commun joue une version dans Windows Sandbox |

### À reporter dans les applis

**Socle et socle commun** : la PR « Monter le socle » porte tout. Le workflow passe chaque mardi ; pour ne pas
l'attendre, lance `gh workflow run "Monter le socle" --ref main` dans l'appli. Si la PR reste `blocked` alors que ses
checks lancés par le workflow sont verts, `.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et la
rouvre sous ton nom. Une appli encore en 2.20.0 (Aria-Shield et Aria-Studio, au 25 décembre 2026) lit aussi les reports
de la 2.21.0.

**Fichiers à marqueurs, à reporter à la main** :

- `.github/workflows/monter-socle.yml`, sans ses blocs `MODELE`. Reporté avant la montée, il régénère déjà la liste des
  licences dans la PR de la 2.22.0. Reporté après, lance `.\tools\licences-rust.ps1` sur la branche de la montée.
- Aria-Studio n'a pas `tools/licences-rust.ps1` : dans les deux étapes de licences du workflow, conditions comprises,
  elle met son propre script, `.\tools\licences-tierces.ps1 -Ecrire`.

**Code de l'appli** : rien d'obligatoire. À reprendre quand l'appli s'y prête :

- **Contenu du dossier de données** : `.contenu_des_donnees(&["campagnes", "personnages"])` dans Aria-JDR. Les autres
  déclarent ce que leur fiche range dans ce dossier, dans les mots de l'utilisateur ; une appli qui n'y a que les
  fichiers du socle ne déclare rien.
- **Tests qui fabriquent une `Identite`** : ils lui ajoutent `contenu: []`.
- **Couleurs recopiées** : `PALETTE` les remplace, sans rien changer à l'écran, dans `interface/src/lib/caps.ts`
  (Aria-Atrium), `interface/src/App.svelte` (Aria-Cockpit), `interface/src/lib/motif.ts` (Aria-Vault) et
  `interface/src/couloirs.ts` (Aria-Shield, le rouge seulement).
- **Parcours d'essai** : `tools\essai-bac-appli.ps1` joue ce qui est propre à l'appli (« Essayer une version » de
  `CONTRIBUTING.md`). Une appli dont l'assistant ne se ferme pas par « Passer » y pose `$boutonAssistant` ; pour
  Aria-Studio, `'^Plus tard$'`.

**Recette** : le kit joue les cases qui se prouvent seules, une fois ses photos regardées. Restent à la main la mise à
jour que propose l'appli, la demande de droits de Windows et un PC où le contrôle intelligent des applications est
actif.

## v2.21.0

Une version qui montre en grand une opération que l'utilisateur attend, garde les noms de ses fichiers hors du journal
et les boutons d'un dialogue en vue. La PR « Monter le socle » suffit, fichiers du socle commun compris : aucune
fonction publique n'est retirée, aucune permission n'est à ajouter. Seule Aria-Cockpit a des tests à compléter, dits
plus bas.

**Dans toutes les applis, sans rien changer :**

- **Journal** (#492, signalé par Aria-Atrium) : un fichier réécrit ou restauré n'y laisse plus son nom ni son dossier,
  et le diagnostic exporté masque ceux des anciennes lignes. La copie se retrouve par sa date, dans la page « Journal ».
- **Dialogues** (#498, signalé par Aria-Atrium) : dans une petite fenêtre, seul le contenu défile ; le titre et les
  boutons restent en vue.
- **Tâches longues** (#503) : une fenêtre qui s'ouvre montre les tâches déjà lancées, et une annulation arrivée trop
  tard ne reste plus affichée comme demandée.

**Au choix de l'appli**, avec leur mode d'emploi dans `socle/LISEZ-MOI.md` :

- **Écran « en cours »** (#503, d'après Aria-Cockpit) : une opération que l'utilisateur attend couvre toute l'appli
  derrière une carte, qui dit ce qui se fait, où ça en est et si le PC est modifié. La barre de titre reste active, et
  l'opération continue en arrière-plan sur demande. L'appli dit aussi si une tâche s'annule ou ne fait que lire.
- **Titre d'une sauvegarde** (#499, demandé par Aria-Atrium) : l'appli peut nommer chaque sauvegarde de la page
  « Journal », quand ses fichiers ne portent qu'un numéro.
- **Corbeille** (#500, demandé par Aria-Cockpit) : le module `corbeille` envoie des fichiers à la corbeille de Windows,
  et refuse, en disant pourquoi, ceux qu'elle ne garderait pas.
- **Zip à plat** (#494, demandé par Aria-Vault) : une appli dont une ancienne version ne lit qu'un zip sans dossier le
  déclare, et `publier.ps1` contrôle cette forme.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #492 | Journal : un fichier réécrit ou restauré n'y laisse plus son nom |
| #494 | Publication : une appli peut déclarer un zip à plat |
| #498 | Dialogue : garde le titre et les boutons en vue quand le contenu dépasse |
| #499 | Sauvegardes : l'appli peut donner un titre à chacune |
| #500 | Corbeille : un module y envoie des fichiers sans jamais les effacer |
| #502 | Socle commun : nomme la décision 0023, qu'une montée laissait de côté |
| #503 | Tâches longues : un écran « en cours » en option, sur toute l'appli |

### À reporter dans les applis

**Socle et socle commun** : la PR « Monter le socle » porte tout. Le workflow passe chaque mardi ; pour ne pas
l'attendre, lance `gh workflow run "Monter le socle" --ref main` dans l'appli. Si la PR reste `blocked` alors que ses
checks lancés par le workflow sont verts, `.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et la
rouvre sous ton nom.

**Fichiers à marqueurs, à reporter à la main** : aucun workflow ne change depuis la 2.20.0. Deux textes changent :

- README : « des noms de fichiers que tu as choisis peuvent y figurer » devient la phrase du modèle, une fois le socle
  monté. Aria-Atrium, Aria-Etabli, Aria-Portail et Aria-Vault l'ont encore.
- `docs/FICHE.md` : la ligne « Écritures hors du dossier de données » cite le module `corbeille`, pour une appli qui
  l'active.

**Gestes à la main** : une appli dont une ancienne version ne lit qu'un zip à plat crée `tools\zip-a-plat.txt`, qui dit
laquelle et pourquoi, et reprend du modèle la fin de `tools\empaqueter.ps1`. Aria-Vault fait déjà ce zip : la
déclaration lui suffit.

**Code de l'appli** : rien d'obligatoire. À reprendre quand l'appli s'y prête :

- **Écran « en cours »** : `tache.en_grand()` au lancement de chaque opération que l'utilisateur attend, avec
  `lecture_seule()` ou `sans_annulation()` si c'est le cas. Jamais pour un téléchargement, une sauvegarde quotidienne ou
  un démarrage ordinaire. Un dialogue qui lance l'opération se ferme en la lançant.
  - Aria-Cockpit remplace son propre écran : `EcranEnCours.svelte`, `en-cours*.ts`, `appli/src/suivi.rs` et ses listes
    d'opérations annulables ou en lecture.
  - Aria-Vault : certificat, restauration, import, reprise des données, sauvegarde demandée, démarrage après un
    changement de Vaultwarden.
  - Aria-Shield : ses opérations passent d'abord par une tâche du socle.
- **Tests qui fabriquent un `Avancement`** : ils lui ajoutent `debut`, `annulable`, `lectureSeule` et `enGrand`. Sans
  `annulable`, « Annuler » ne se montre pas. Seule Aria-Cockpit en a.
- **Journal** : les lignes écrites par l'appli suivent la même règle, sans nom de fichier choisi par l'utilisateur. Une
  appli qui évitait `fichiers::reecrire` pour cette raison (Aria-Atrium) peut y revenir.
- **Corbeille** : une appli qui y envoie des fichiers de l'utilisateur active le module et retire son propre code ; le
  contrat ne reconnaît la corbeille que par lui. Aria-Atrium est concernée (`suppression.rs`).
- **Titre d'une sauvegarde** : `.titre_de_sauvegarde(…)`, pour une appli dont les fichiers portent un numéro.

**Recette** : `docs/RECETTE.md` a deux cas de plus, la corbeille et l'écran « en cours », pour une appli qui s'en sert.

## v2.20.0

Une version qui protège mieux les données de l'utilisateur, laisse suivre et annuler une mise à jour, et apporte des
briques facultatives. La PR « Monter le socle » suffit pour la crate et le paquet : aucune fonction publique n'est
retirée, aucune permission n'est à ajouter, et les huit applis au socle passent leurs contrôles avec cette version sans
changer de code. Les fichiers du socle commun suivent seuls dans une appli dont le workflow de montée a l'étape
« Fichiers du socle commun » (Aria-Studio, au 23 décembre 2026) ; les autres font une fois le rattrapage décrit plus
bas. Trois PR relèvent de la sécurité : #432, #454 et #461.

**Dans toutes les applis, sans rien changer :**

- **Réglages et listes** (#450, #452, #468) : un antivirus ou une sauvegarde qui tient un fichier un instant ne fait
  plus revenir les réglages à leur valeur d'usine, ni disparaître les déclarations des autres applis dans le dossier
  commun. Le socle relit, puis refuse d'écrire en disant pourquoi. Une valeur illisible de l'appli ne remet plus les
  autres à leur valeur par défaut, et `reglages.json` est sauvegardé avant que l'appli n'écrive par-dessus.
- **Documents de l'utilisateur** (#461, #488) : un document réécrit par `fichiers::reecrire`, ou restauré depuis le
  Journal, garde ses droits d'accès, ses flux attachés et sa date de création ; il prenait jusque-là les droits de son
  dossier. Restaurer `reglages.json` se fait d'un seul geste : une coupure de courant à cet instant ne laisse plus un
  fichier absent, lu comme une installation neuve.
- **Mise à jour** (#464, #478) : le téléchargement montre sa progression et s'annule. Un échec va au Journal, avec sa
  raison. La version gardée pour revenir en arrière ne part qu'une fois les fichiers remplacés : une mise à jour ratée
  ne la fait plus perdre. Ce que la nouvelle version ne livre plus quitte le dossier du programme. Une appli élevée en
  permanence n'a encore ni progression ni « Annuler ».
- **Téléchargements** (#442, #458) : un fichier déjà arrivé en entier se vérifie sans être redemandé au serveur, et
  « Annuler » est entendu pendant cette vérification.
- **Arrêt et relance** (#479, #487) : relancer l'exe d'une appli ouverte ramène sa fenêtre sans rejouer sa préparation.
  La relance qui finit une mise à jour n'ouvre plus deux versions à la fois, et une appli fermée pendant sa mise à jour
  reste fermée.
- **Installation** (#436, signalé par Aria-Atrium et Aria-JDR ; #477, #483) : acceptée juste après un refus, elle reste
  entière. Ses conseils valent aussi sans icône de notification et sans contrôle de compte de Windows. Un long chemin ne
  cache plus ses boutons.
- **Désinstallation** (#439, signalé par Aria-JDR ; #481) : le bilan nomme les dossiers que l'appli garde, et ne
  conseille plus de supprimer le dossier de données entier quand il en reste. La copie de l'exe s'efface d'elle-même.
  Dans une appli élevée en permanence, la fenêtre ne se fige plus pendant que Windows demande son accord, et les données
  ne s'effacent que depuis une appli ouverte d'un double-clic.
- **Fenêtre** (#433, #448) : elle s'ouvre en entier dans l'écran, même agrandi. Quand l'interface ne s'est pas chargée,
  la fermer arrête l'appli, même en arrière-plan.
- **Documents ouverts depuis l'Explorateur** (#453, #459) : ouverts ensemble, ils arrivent tous. Un nom de fichier mal
  formé n'empêche plus l'appli de s'ouvrir.
- **Instance unique** (#427, demandé par Aria-MD) : elle suit le dossier de données. Une appli lancée dans un profil
  jetable tourne à côté de celle qui est ouverte.
- **Échanges entre applis** (#454, #484) : chaque demande s'ouvre dans son propre dialogue et ne reçoit qu'une réponse ;
  cinq au plus attendent. Aucune appli n'active encore ce module.
- **Reprise et rangement d'une ancienne version** (#460, #465, #467) : une reprise faite ou commencée ne se rejoue
  plus ; coupée en route, elle se dit au lancement suivant. Les liens laissés de côté sont nommés. Une copie à moitié
  faite est retirée avant d'être refaite. Le bilan du rangement dit quand sa note n'a pas pu s'écrire.
- **Moteurs partagés** (#434) : un moteur s'installe sous son propre verrou, sans bloquer les autres applis pendant son
  téléchargement, et un verrou part avec son processus. Une version dont l'essai a échoué ou a été coupé n'est plus
  choisie. Si une appli encore au socle 2.17 à 2.19 se sert d'une telle version, elle devra la télécharger de nouveau :
  l'installation suivante la retire.
- **Journal et erreurs** (#449, #473, #475, #489) : un « Démarrer avec Windows » refusé par Windows y laisse une ligne,
  comme un contenu refusé par la politique de sécurité de la fenêtre. Un chemin s'y lit sans le préfixe de Windows.
  Après une reprise, les réglages d'usine ne s'y notent plus comme des changements, et un champ au nom sensible se
  masque aussi à l'intérieur d'un objet.
- **Interface** (#441, #444, #463, #469) : le contour du focus se voit, le menu de l'icône se parcourt au clavier, et un
  bouton qui se grise garde le focus. Une erreur se lit dans le dialogue où l'on agit. Un lecteur d'écran entend le
  début et la fin d'une tâche, au lieu de chaque pas.
- **Tâches longues** (#431) : une tâche lâchée sans `finir` se montre interrompue, au lieu de finie à 100 %.
- **Identité** (#435, signalé par Aria-Studio et Aria-Vault) : la lire avant de la définir ne la fige plus.

**Au choix de l'appli**, avec leur mode d'emploi dans `socle/LISEZ-MOI.md` :

- **Avant de quitter, pendant une mise à jour** (#486, d'après Aria-Cockpit et Aria-Studio) : `Appli::avant_de_quitter`
  remet en place ce que l'appli a changé ailleurs, ou arrête ses moteurs, avant tout arrêt ; il a quatre secondes au
  plus. `Appli::pendant_mise_a_jour` ferme la file de l'appli pendant que l'exe se remplace.
- **Réglages de Windows à rendre** (#476, d'après Aria-Shield et Aria-Cockpit) : le module `reglages-windows` garde la
  valeur d'origine avant le changement, la remet, et ne l'oublie qu'après avoir relu Windows.
- **Icône** (#440, d'après Aria-Studio) : `EtatIcone::propres` ajoute jusqu'à six lignes d'état propres à l'appli, et
  `Appli::sur_ouverture` est appelé à chaque ouverture de la fenêtre.
- **Dossiers récents** (#428, demandé par Aria-MD) : `Appli::dossiers_recents` tient leur liste à part de celle des
  fichiers.
- **Fenêtre visible** (#466, d'après Aria-Cockpit) : `visibilite` dit si la fenêtre se voit, et `repeterVisible` ne
  répète un travail que pendant ce temps-là.
- **Composants** (#445, d'après Aria-Atrium ; #455, d'après Aria-MD) : `serree` sur `SousOnglets`, pour un volet étroit,
  et `Case`, la case à cocher des Paramètres. Les sous-onglets se parcourent aussi au clavier, dans toutes les applis.
- **Modèles partagés** (#482) : `moteurs::oublier_modele` et `moteurs::utilisateurs_du_modele`, à côté de
  `declarer_modele`.
- **Service de ce PC** (#432) : `http::configuration_locale()` appelle un moteur local en direct, sans passer par le
  proxy de Windows ni suivre de redirection.
- **Appli qui succède à une ancienne version** (#437, #451 et #462, d'après Aria-Studio ; #438, d'après Aria-Cockpit ;
  #451, aussi d'après Aria-Shield) : `Appli::avant_ecriture` convertit les anciennes données avant la première écriture,
  `Appli::argument_ancien` dit ce que devient un ancien argument, `Appli::reprendre_sans` laisse de gros dossiers hors
  de la copie, `reprise::noter` inscrit une reprise faite par l'appli, et `Appli::reprendre_demarrage` garde l'ancien
  démarrage avec Windows, au nom de l'appli.

**Outils du socle commun :**

- `fusionner.ps1 -Pr N` (#457), nouveau : il attend les checks, fusionne la tête relue et remet le poste sur la branche
  par défaut à jour. `-Montrer` donne son plan.
- `licences-versions.ps1` (#471), nouveau : il compare les versions citées par `LICENCES-TIERS.txt` à celles que l'appli
  livre, et `-Corriger` met les bonnes. `verifier-release.ps1` refuse une version tant qu'il en reste une périmée.
- `publier.ps1` (#456, #471) : il rend courante une préversion déjà publiée, et dit avant le tag combien de commits sont
  venus depuis le dernier essai. `-Commit <sha>` refuse le tag si la branche a bougé.
- `preparer-version.ps1` (#443, signalé par Aria-Studio ; #456) : il prépare aussi la première version d'une appli
  neuve, et prévient une appli qui génère ses licences avec un autre outil.
- `essai-profil.ps1` (#427, #446) : il échoue si l'appli plante ou si sa fenêtre reste vide, et se lance même quand
  l'appli est ouverte.
- `nettoyer.ps1 -ArbresDeTravail` (#447) retire les arbres de travail de git finis ; `monter-socle.ps1` (#430) s'arrête
  devant une retouche non commitée au lieu de l'écraser ; `verifier-socle.ps1` (#474) signale aussi un workflow du socle
  absent.
- Textes (#425, #426, #470) : la recette et le guide suivent le code, et les décisions propres à une appli ont leur
  dossier, `docs/decisions-appli/`.

**Dépôt modèle seul** : le workflow « Essai des applis » joue les contrôles de chaque appli avec le socle avant qu'une
version sorte, et `publier.ps1` en donne le résultat avant le tag (#485). `init.ps1` vérifie ce dont il a besoin avant
de changer un fichier (#429). `etat-flotte.ps1` dit le retard, les workflows, les modules et les droits de chaque appli
(#474). `stacks/LISEZ-MOI.md` explique comment poser le modèle dans un dépôt qui existe déjà (#472). Le manifeste du
socle se lit sans `build.rs` à côté, ce qui arrêtait Dependabot sur le squelette (#424).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #425 | Contribuer : le préfixe de branche projet/ rejoint la liste |
| #424 | Socle : Dependabot lit de nouveau les crates du squelette |
| #426 | Décisions : un dossier à part pour celles d'une appli |
| #427 | Instance unique : elle suit le dossier de données |
| #428 | Récents : une liste de dossiers, à part des fichiers |
| #429 | Création d'une appli : init.ps1 vérifie cargo, npm et le tag du socle avant de rien changer |
| #430 | Montée du socle : une retouche non commitée arrête la reprise des fichiers au lieu de disparaître |
| #432 | Client HTTP : un service de ce PC s'appelle en direct, sans proxy ni redirection |
| #431 | Tâches longues : une tâche lâchée en route se montre interrompue, pas finie à 100 % |
| #434 | Dossier commun : un moteur s'installe sans bloquer les autres applis, et un verrou part avec son processus |
| #436 | Installation : des conseils qui valent sans icône et sans contrôle de compte |
| #439 | Désinstallation : le bilan nomme ce qui est gardé, la copie de l'exe part d'elle-même |
| #438 | Appli : dire ce que deviennent les arguments d'une ancienne version |
| #435 | Identité : la lire avant de la définir ne la fige plus |
| #437 | Appli : convertir les données d'une ancienne version avant la première écriture |
| #440 | Icône : des lignes d'état propres à l'appli, et un rappel à l'ouverture |
| #442 | Téléchargement : un fichier déjà complet se vérifie sans être redemandé |
| #443 | Versions : une appli sans licences-rust.ps1 sait que sa liste reste à régénérer |
| #445 | Sous-onglets : variante serrée pour un volet étroit, et le clavier |
| #444 | Dialogues : une erreur se lit dans le dialogue où l'on agit |
| #446 | Essai en profil jetable : un plantage ou une fenêtre vide le fait échouer |
| #447 | Nettoyer : -ArbresDeTravail retire les arbres de travail finis |
| #449 | Démarrage avec Windows : un refus va au journal, avec sa raison |
| #448 | Fenêtre vide : la fermer arrête l'appli, même en arrière-plan |
| #450 | Réglages : une valeur illisible de l'appli n'efface plus les autres |
| #451 | Reprise : laisser des dossiers sur place, noter une reprise faite par l'appli |
| #453 | Fichiers : les documents ouverts ensemble depuis l'Explorateur arrivent tous |
| #452 | Données : un registre qui ne se lit pas n'est plus réécrit presque vide |
| #455 | Case à cocher : un composant commun, dans les Paramètres et pour les applis |
| #454 | Demande d'échange : un dialogue par demande |
| #457 | Fusionner : un outil commun attend les checks, fusionne et range le poste |
| #456 | Publier : une préversion passe en version courante, et une appli neuve sort sa première version |
| #433 | Fenêtre : elle s'ouvre en entier dans l'écran, même agrandi |
| #458 | Téléchargement : « Annuler » est entendu pendant la vérification finale |
| #460 | Ancienne version : une note de rangement qui ne s'écrit pas se dit dans le bilan |
| #459 | Démarrage : un nom de fichier mal formé n'empêche plus l'appli de s'ouvrir |
| #441 | Icône : le menu se parcourt au clavier et survit à Alt+F4 |
| #462 | Ancienne version : une entrée de démarrage déjà bonne passe au nom de l'appli |
| #463 | Accessibilité : un focus qui se voit, des tâches annoncées, des listes entières |
| #465 | Reprise : une reprise faite ou commencée ne se rejoue plus |
| #464 | Mise à jour : le téléchargement se suit et s'annule |
| #461 | Fichiers : un document réécrit garde ses droits, ses flux et sa date de création |
| #466 | Fenêtre visible : un état partagé, et un travail répété seulement quand elle se voit |
| #467 | Reprise : les liens laissés de côté se disent, une copie coupée se refait |
| #468 | Données : des réglages tenus par un autre programme ne reviennent plus à zéro |
| #469 | Interface : un bouton qui se grise garde le focus, et l'assistant suit les Paramètres |
| #470 | Docs : la recette et le guide suivent le code |
| #471 | Versions : composants cités et commits non essayés se voient avant le tag |
| #472 | Docs : poser le modèle dans un dépôt qui existe déjà |
| #473 | Erreurs : un chemin se lit sans le préfixe de Windows |
| #475 | Interface : un contenu refusé par la politique de sécurité se lit au journal |
| #476 | Réglages de Windows à rendre : valeur d'origine gardée avant, relue avant d'être oubliée |
| #477 | Installation : acceptée juste après un refus, elle reste entière |
| #478 | Mise à jour : ce que la nouvelle version ne livre plus part, pas seulement les DLL |
| #479 | Démarrage : relancer l'exe d'une appli ouverte ne rejoue plus sa préparation |
| #481 | Désinstallation d'une appli élevée : la fenêtre ne se fige plus à la fermeture |
| #482 | Modèles partagés : une appli peut dire qu'elle ne s'en sert plus |
| #483 | Installation et menu de l'icône : un long chemin ne cache plus rien |
| #484 | Échanges entre applis : cinq demandes au plus attendent une réponse |
| #474 | Flotte : retard, PR périmée, workflow absent, modules et droits de chaque appli |
| #485 | Socle : chaque appli passe ses contrôles avec lui avant une version |
| #486 | Fenêtre : un rappel avant l'arrêt, une file fermée pendant la mise à jour |
| #488 | Données : une coupure de courant n'efface ni les réglages ni un avertissement |
| #489 | Journal : un réglage d'usine n'est plus noté comme un changement |
| #487 | Arrêt et relance : ni deux applis ouvertes, ni appli rouverte après sa fermeture |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » monte la crate et le paquet. Le workflow passe chaque mardi ; pour ne pas
l'attendre, lance `gh workflow run "Monter le socle" --ref main` dans l'appli. Si la PR reste `blocked` alors que ses
checks lancés par le workflow sont verts, `.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et la
rouvre sous ton nom. Une PR de montée vers la 2.19.0 encore ouverte n'a plus d'objet : ferme-la.

**Socle commun** : une appli dont `.github/workflows/monter-socle.yml` a l'étape « Fichiers du socle commun » n'a rien à
faire, la PR de montée les reprend. Les autres font le rattrapage une fois, la PR de montée vers la 2.20.0 fusionnée,
dans une PR à part :

1. Depuis un clone du dépôt modèle à jour, liste les fichiers à reprendre ; la même commande sans `-Montrer` les pose
   dans l'index de l'appli :

   ```powershell
   .\tools\monter-socle.ps1 -Action Fichiers -Vers 2.20.0 -Depot "<dossier de l'appli>" -Montrer
   ```

2. Reporte `.github/workflows/monter-socle.yml` d'après celui du modèle, sans le bloc entre `MODELE:debut` et
   `MODELE:fin`.
3. `.\tools\verifier-socle.ps1`, dans l'appli, ne doit plus signaler aucun écart.

**Fichiers à marqueurs, à reporter à la main** : aucun workflow ne change depuis la 2.19.0. Deux textes changent :

- `.github/release-notes.md` : son commentaire dit quoi écrire dans les notes d'une appli élevée en permanence, et dans
  celles d'une version d'essai.
- `docs/FICHE.md` : la ligne « Écritures hors du dossier de données » cite le module `reglages-windows`, pour une appli
  qui l'active.

**Gestes à la main** :

- Une appli qui a ses propres pages dans `docs/decisions/` les déplace dans `docs/decisions-appli/`, dont le
  `LISEZ-MOI.md` se reprend du modèle. `docs/decisions/` appartient au socle : la montée remplace son `LISEZ-MOI.md`.
- À la prochaine version de l'appli, `.\tools\licences-versions.ps1 -Corriger` remet à jour les versions citées par
  `LICENCES-TIERS.txt`. `preparer-version.ps1` le fait de lui-même.

**Code de l'appli** : rien d'obligatoire. À connaître :

- Un `EtatIcone` écrit champ par champ se termine par `..EtatIcone::default()` : il a un champ public de plus,
  `propres`.
- Une page qui écoute `fichiers-ouverts` appelle aussi `fichiersOuverts()`, après s'être abonnée ; sans cela, elle ne
  reçoit plus rien.
- Le dossier de données peut recevoir deux traces de plus : `donneesReprises` dans `reglages.json`, après une reprise,
  et `windows-origine.json`, avec le module `reglages-windows`.

À reprendre quand l'appli s'y prête :

- la structure des réglages de l'appli porte `#[serde(default)]` : sans lui, une valeur illisible remet encore tous ses
  champs à leur valeur par défaut ;
- un greffon Tauri posé sur `RunEvent::Exit` pour tout remettre en place devient `Appli::avant_de_quitter` ;
- un document de l'utilisateur écrit sans `fichiers::reecrire` y passe, pour garder ses droits et sa copie ;
- un client fait de `configuration().https_only(false)` prend `http::configuration_locale()` ;
- une relecture à intervalle fixe, faite pour l'affichage, passe par `repeterVisible` (contrat, « Sobriété ») ;
- un modèle partagé que l'appli supprime ou remplace se retire par `moteurs::oublier_modele`.

**Recette** : `docs/RECETTE.md` a des cases nouvelles, dont une section à jouer juste après le passage en version
courante. Trois points n'ont pas pu être essayés sur le socle seul ; regarde-les de près dans la première appli qui le
livre :

- la progression et « Annuler » d'une vraie mise à jour. C'est l'appli installée qui télécharge : ils se voient à partir
  de la mise à jour suivante ;
- la désinstallation d'une appli élevée en permanence, avec l'accord demandé par Windows ;
- la fin de la session de Windows, pour une appli qui pose `Appli::avant_de_quitter`.

## v2.19.0

Une version d'outillage, sans changement dans la crate ni dans le paquet. « Monter le socle » reprend désormais aussi
les fichiers du socle commun, `release.yml` crée bien son brouillon quand la signature est coupée, et les scripts
tiennent face à une coupure réseau. La PR « Monter le socle » ne suffit pas cette fois : chaque appli fait un dernier
rattrapage à la main, décrit ci-dessous, et n'aura plus à le refaire.

- **Montée du socle** (#405, décision 0021) : la PR « Monter le socle » reprend `tools/socle.txt` et chaque fichier qu'il
  nomme, tels qu'au tag de la version montée. Les workflows n'en font pas partie : ils restent à reporter à la main.
- **Release** (#407, vu sur Aria-Atrium) : sans `SIGNPATH_ACTIF`, le `release.yml` de la 2.18.0 finissait en succès sans
  créer de brouillon, et le numéro de version était perdu. Le job `publication` ne dépend plus de `signature`.
- **Comparaison au modèle** (#412, demandé par Aria-Atrium) : `verifier-socle.ps1` compare l'appli au tag du socle qu'elle
  épingle, et non plus à `main`, souvent en avance. `-Ref main` garde l'ancienne comparaison. `etat-flotte.ps1`, du modèle
  seul, compte de même, et montre à part la version épinglée et la dernière publiée.
- **Coupures réseau** (#413, demandé par Aria-Atrium) : `publier.ps1` et `verifier-socle.ps1` refont une lecture de GitHub
  coupée, trois fois au plus. Le tag, le push et la publication ne sont jamais refaits seuls. `publier.ps1 -Suivre`
  reprend le suivi d'un tag déjà poussé, et une panne ne passe plus pour un tag absent.
- **Protections du dépôt** (#404) : `proteger-depot.ps1 -Oui` applique le plan sans question, sauf l'étape qui donne à
  Actions le droit d'ouvrir et d'approuver des PR : elle élargit un droit, et attend un lancement avec la question.
- **Dependabot** (#414, d'après Aria-Atrium) : la crate `windows` ne monte plus sans `webview2-com`, qui la tire par Tauri.
  Montée seule, elle fait vivre deux versions aux types incompatibles.
- **Versions d'essai** (#415, d'après Aria-Atrium) : le contrat dit où vont leurs lignes du CHANGELOG. Elles restent dans
  « Non publié » jusqu'à la version publiée.
- **Icône** (#403) : `icone.ps1` rend les tailles de 16 à 64 px sur une seule planche. Edge calait souvent sur une toute
  petite fenêtre.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #403 | Icône : les petites tailles se rendent sur une planche, jamais dans une fenêtre minuscule |
| #404 | Protection du dépôt : -Oui applique le plan sans question, sauf ce qui élargit un droit |
| #405 | Monter le socle : la PR reprend aussi les fichiers du socle commun |
| #407 | Release : la publication n'est plus sautée quand la signature est coupée |
| #412 | Socle commun : l'appli est comparée au tag qu'elle épingle, pas à la pointe du modèle |
| #415 | Contrat : les lignes d'une version d'essai restent dans « Non publié » |
| #414 | Dependabot : la crate windows ne monte plus sans webview2-com |
| #413 | Outils : une coupure réseau n'arrête plus la publication ni la comparaison du socle |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » monte la crate et le paquet, au contenu inchangé. Si elle reste `blocked` alors que
ses checks lancés par le workflow sont verts, `.\tools\debloquer-montees.ps1`, lancé depuis le dépôt modèle, la ferme et
la rouvre sous ton nom.

**Socle commun, dernier rattrapage à la main** : aucune appli n'a encore l'étape « Fichiers du socle commun » dans son
workflow de montée. Une fois la PR de montée vers la 2.19.0 fusionnée, dans une PR à part :

1. Depuis un clone du dépôt modèle à jour, liste les fichiers à reprendre ; la même commande sans `-Montrer` les pose
   dans l'index de l'appli :

   ```powershell
   .\tools\monter-socle.ps1 -Action Fichiers -Vers 2.19.0 -Depot "<dossier de l'appli>" -Montrer
   ```

2. Reporte `.github/workflows/monter-socle.yml` d'après celui du modèle, sans le bloc entre `MODELE:debut` et
   `MODELE:fin`.
3. `.\tools\verifier-socle.ps1`, dans l'appli, ne doit plus signaler aucun écart.

Les montées suivantes reprendront ces fichiers seules.

**Fichiers à marqueurs, à reporter à la main** :

- `.github/workflows/release.yml` : prends celui de la **2.19.0, jamais celui de la 2.18.0**. Une appli qui a déjà les jobs
  `signature` et `empaquetage` reprend la condition `if:` du job `publication` ; Aria-Atrium l'a déjà fait. Une appli
  encore sur l'ancienne chaîne passe directement à celle-ci, avec les consignes de la section v2.18.0.
- `.github/dependabot.yml` : dans le bloc `cargo`, ajoute la règle `ignore` de la crate `windows`, telle qu'elle est dans
  `stacks/rust-tauri/_socle/dependabot.txt`. Aria-Atrium l'a déjà. Une PR qui monte `windows` seule se ferme.

**Fichiers du squelette, à reprendre s'ils n'ont pas été changés dans l'appli** : `tools/icone.ps1`.

**Gestes à la main** : une appli qui ajoutait un bloc du CHANGELOG par version d'essai laisse ces lignes dans
« Non publié ».

**Recette** : l'étape « Fichiers du socle commun » n'a pas encore tourné dans une vraie appli. À relire de près sur la
première PR de montée qui suivra le rattrapage.

## v2.18.0

Une version d'outillage et de durcissement, sans rien qui casse. Le fond animé montre une image fixe quand Windows
demande moins d'animations, comme le promet le contrat. Les API des notifications ne se compilent plus que pour les
applis qui ont la fonction `notifications`. La signature de l'exe passe dans un job à part, que rien du dépôt ne
touche. `publier.ps1` sait attendre les checks du commit du tag, et un nouvel outil du modèle débloque les PR « Monter
le socle ». La crate et le paquet arrivent par la PR « Monter le socle » ; le reste (`publier.ps1`, `release.yml`,
fichiers du squelette) se reprend à la main, ci-dessous.

- **Fond animé** (#397) : quand Windows demande moins d'animations, le fond n'est plus coupé. Il montre une seule
  image, décor et éléments immobiles, sans boucle d'animation, redessinée seulement si la zone change de taille.
  `fond.actif` à faux coupe toujours le fond. `modeFond` rend un mode de plus, `fixe`.
- **Notifications** (#400) : `Data_Xml_Dom` et `UI_Notifications` de la crate `windows` ne se compilent qu'avec la
  fonction `notifications`.
- **Release** (#396) : la chaîne passe à quatre jobs (build, signature, empaquetage, publication). Le job `signature`
  n'a ni checkout ni script du dépôt, et il est le seul à recevoir le jeton SignPath, rangé dans l'environnement GitHub
  `signature`. Le zip, l'empreinte et BUILDINFO se font après, sur l'exe signé ; une signature ratée arrête tout.
- **Publication** (#394) : `publier.ps1 -Publier -AttendreChecks` attend `squelettes` (s'il existe) et les analyses
  CodeQL du commit du tag, et refuse de publier si l'un échoue ou manque.
- **Montée du socle** (#395) : `tools/debloquer-montees.ps1`, du modèle seul, ferme puis rouvre depuis ton compte les
  PR « Monter le socle » retenues par les runs `pull_request` du bot (`action_required`). `-Montrer` montre le plan,
  `-Oui` le fait sans question.
- **Squelette** : `devUrl` sur `127.0.0.1` comme le serveur de Vite (#399), deux tests Rust d'exemple pour
  `disque::espace` (#401), un verrou aligné sur celui du socle (tauri 2.13.0, sha2 0.11.3, ureq 3.6.0, #393).
  TypeScript 7.1.2 et svelte-check 4.8.0 dans le socle et le squelette (#389).
- **Icône** (#398) : `icone.ps1` et le banc de rendu du paquet trouvent Edge installé sous
  `Microsoft\EdgeCore\<version>\`.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #388 | Ports : 8720 pour le serveur local d'Aria Atrium |
| #389 | Dépendances : TypeScript 7.1.2 et svelte-check 4.8.0 dans le socle et le squelette |
| #375 | Bump the socle-cargo-mineures group across 1 directory with 3 updates |
| #390 | Bump the squelette-npm-mineures group across 1 directory with 5 updates |
| #391 | Bump the socle-npm-mineures group across 1 directory with 6 updates |
| #352 | Bump the mises-a-jour-mineures group across 1 directory with 4 updates |
| #392 | Registre des applis : relevé du 20 décembre, socle épinglé de chaque appli |
| #393 | Dépendances : le verrou du squelette résout les mêmes versions que celui du socle |
| #395 | Monter le socle : un outil ferme puis rouvre les PR de montée retenues par les runs du bot |
| #396 | Release : la signature passe dans un job séparé, qui n'exécute aucun code du dépôt |
| #397 | Fond animé : une image fixe quand Windows demande moins d'animations, comme le dit le contrat |
| #399 | Squelette : devUrl sur 127.0.0.1, l'adresse où écoute le serveur de Vite |
| #398 | Icône et banc de rendu : Edge est trouvé aussi sous EdgeCore\<version> |
| #400 | Socle : les API de Windows des notifications ne se compilent qu'avec la fonction notifications |
| #401 | Squelette : deux tests Rust d'exemple pour la mesure du disque |
| #394 | Publication : -AttendreChecks attend squelettes et CodeQL sur le commit du tag |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » monte la crate et le paquet. Si elle reste `blocked` alors que ses checks lancés
par le workflow sont verts, lance depuis le dépôt modèle `.\tools\debloquer-montees.ps1 -Montrer`, puis sans
`-Montrer` : il la ferme et la rouvre sous ton nom.

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard. Seul `tools/publier.ps1`
change (option `-AttendreChecks`).

**Fichiers à marqueurs, à reporter à la main** :

- `.github/workflows/release.yml`, en gardant les outils de la stack de l'appli et ses étapes propres (zips de
  transition, fichiers en plus). Les jobs deviennent `build`, `signature`, `empaquetage` et `publication` ;
  `publication` dépend de `empaquetage`. Avant d'activer la signature, range le secret `SIGNPATH_JETON_API` dans
  l'environnement `signature`, limité aux tags `v*` (l'en-tête du fichier donne les commandes). Essai :
  `gh workflow run Release --ref main`, puis le zip de l'artefact `release` relu (exe, BUILDINFO, fichiers.txt).
- `docs/POLITIQUE-SIGNATURE.md` : la ligne sur le job de signature à part.

**Fichiers du squelette, à reprendre s'ils n'ont pas été changés dans l'appli** :

- `tools/icone.ps1` : Edge trouvé sous `EdgeCore`.
- `appli/tauri.conf.json` : `devUrl` sur `http://127.0.0.1:1420`, si `interface/vite.config.ts` écoute sur
  `127.0.0.1`.

**Code de l'appli** : rien d'obligatoire. Le motif d'une appli (prop `motif` de `Fenetre`) dessine aussi l'image
fixe, sans rien changer. Une appli qui veut TypeScript 7 reprend les lignes de #389 dans `interface/package.json` et
`interface/tsconfig.json` (`@sveltejs/ts-content-mapper`, `contentMappers`).

**Recette** : sur une appli qui a un fond, avec « Effets d'animation » coupé (Paramètres de Windows, Accessibilité,
Effets visuels), le fond montre une image immobile, décor compris, et ne se redessine pas.

## v2.17.0

Un ajout, demandé par Aria-Studio : « Monter le socle » sait monter une appli à plusieurs crates qui prennent
`aria-coeur` (`appli/` et `coeur/`, par exemple), au lieu de ne lire et de ne réécrire que `appli/Cargo.toml`. Il lit tous
les `Cargo.toml` du dépôt, refuse deux versions différentes et les monte ensemble ; une appli sans `.node-version`
n'échoue plus sur la version de Node.js. La crate et le paquet ne changent pas : cette version ne se reçoit pas par la
PR « Monter le socle », mais en reprenant deux fichiers (ci-dessous). Une appli à une seule crate qui ne les reprend pas
continue de monter comme avant.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #380 | Monter le socle : toutes les crates du dépôt qui prennent aria-coeur, et Node sans .node-version (demandé par Aria-Studio, #379) |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard : `tools/monter-socle.ps1`
(nouveau) et `tools/socle.txt`. Reprends-les avant le workflow, qui appelle ce script.

**Fichiers à marqueurs, à reporter à la main** : `.github/workflows/monter-socle.yml`, sans le bloc entre
`MODELE:debut` et `MODELE:fin`. Il appelle `tools/monter-socle.ps1` pour lire et monter tous les `Cargo.toml` qui
prennent `aria-coeur`, et pose un `.node-version` (non suivi par git, jamais commité) tiré du `tests.yml` de l'appli quand
elle n'en a pas.

**Gestes à la main** : Aria-Studio retire les deux écarts que sa PR 400 avait posés dans son `monter-socle.yml` (une
boucle sur `appli/Cargo.toml` et `coeur/Cargo.toml`, et `node-version: "24"`) en reprenant le fichier du modèle.

**Recette** : le workflow n'a pas été joué sur une vraie appli, car il demande une version publiée plus récente que celle
de l'appli. À jouer sur Aria-Studio à la prochaine version du socle : une seule PR, qui change les deux manifestes.

## v2.16.4

Quatre durcissements issus d'une revue de sécurité du socle, sans fonction nouvelle. Mets à jour : la PR « Monter le
socle » suffit, là où elle s'ouvre, et aucun fichier du socle commun ne change.

- **Droits** : la copie élevée ne suit plus les redirections (jonctions, liens) de son dossier de travail, qui est dans le
  profil de l'utilisateur ; elle s'arrête sans rien lire ni écrire si l'un d'eux en est une, et demande à Windows de ne
  plus suivre les jonctions posées sans droits.
- **Fenêtre** : l'Explorateur de Windows se lance par son chemin entier, aux trois endroits où il l'était par son nom
  seul (liens, notes de version, page de WebView2).
- **Fichiers** : un nom de périphérique de Windows (`CON`, `NUL`, `COM1`, avec ou sans extension) n'est jamais un chemin
  accordé, même sous un dossier choisi par l'utilisateur.
- **Dépendances** : `sha2`, qui calcule les empreintes des téléchargements et des mises à jour, quitte la 0.11.2 que
  crates.io a retirée pour la 0.11.3.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #370 | Droits : la copie élevée ne suit pas les redirections de son dossier de travail |
| #371 | Fenêtre : l'Explorateur se lance par son chemin entier |
| #372 | Fichiers : un nom de périphérique de Windows n'est jamais un chemin accordé |
| #373 | Dépendances : sha2 passe de la 0.11.2, retirée de crates.io, à la 0.11.3 |

### À reporter dans les applis

**Socle commun** : aucun fichier ne change.

**Recette** : la copie élevée n'a pas été rejouée avec une vraie élévation (UAC) : les tests du socle couvrent la
logique, pas Windows. À jouer dans Windows Sandbox sur une appli qui élève à la demande (module `droits`), avec une
opération déclarée.

## v2.16.3

Deux changements : le retrait du profil WebView2 après un « Annuler » à la proposition d'installation, que l'essai
d'Aria Cockpit sur la 2.16.2 a montré incomplet, et le droit d'Actions à ouvrir des PR, posé par `proteger-depot.ps1`.
La PR « Monter le socle » suffit au premier ; le second demande de reprendre un fichier du socle commun.

- **« Annuler » à la proposition d'installation** : la 2.16.2 ne créait plus `sauvegardes\` ni `secrets\`, mais le
  profil de WebView2 restait dans `cache\webview\` : ses processus finissent après l'appli, donc après le retrait.
  L'appli relance maintenant son exe en second processus, détaché et sans fenêtre (`--retirer-profil-proposition`), qui
  attend sa fin puis retire le profil, une quinzaine de secondes au plus. Mêmes garde-fous : seulement si le dossier de
  données ne contient que `cache\webview` et qu'aucun programme n'est installé.
- **Protection du dépôt** : `tools\proteger-depot.ps1` pose le droit d'Actions à ouvrir des PR (sans lui, « Monter le
  socle » laisse une issue au lieu de sa PR) sur un dépôt qui a ce workflow, avec l'accord habituel ; le plan dit que
  le même réglage permet aussi à Actions d'approuver une PR.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #367 | Protection du dépôt : le script pose le droit d'Actions à ouvrir des PR. Décidé dans #349, posé à la main sur six dépôts avant |
| #368 | Installation : « Annuler » retire le profil de WebView2 une fois l'appli fermée. Pour Aria Cockpit |

### À reporter dans les applis

**Socle commun** : reprends `tools\proteger-depot.ps1`, que `.\tools\verifier-socle.ps1` signale en retard. Une appli qui l'a déjà reçu peut le relancer en `-Montrer` : il dit si le droit d'Actions à ouvrir des PR manque.

**Recette** : le second lancement qui retire le profil de WebView2 n'a pas été rejoué avec un vrai WebView2 : à rejouer dans Windows Sandbox, avec les mesures d'Aria Cockpit (contenu de `.Aria-<Nom>` à +3 s, +10 s et +20 s après « Annuler »). Tant qu'il tourne, jusqu'à une quinzaine de secondes, l'exe du dossier décompressé ne se supprime pas. L'écriture de `proteger-depot.ps1` n'a pas été rejouée non plus : le réglage a été posé à la main sur six dépôts.

## v2.16.2

Sept défauts du socle, dont deux signalés par Aria Cockpit et cinq trouvés à la relecture du socle. Aucun fichier du
socle commun ne change : la PR « Monter le socle » suffit, là où elle s'ouvre.

- **Journal** : les champs qu'une ancienne version écrivait en plus (un lien vers un rapport, par exemple) survivent à
  la réécriture du journal.
- **Réglages et fichiers récents** : `Reglages::modifier` lit, change et écrit d'un seul tenant ; une commande `async`
  et une case cochée dans les Paramètres, en même temps, ne s'effacent plus. La liste des fichiers récents est protégée
  de la même façon.
- **Installation et mise à jour** : ce que l'ancienne version livrait et que la nouvelle ne livre plus est écarté (en
  `.ancien`, retiré au nettoyage suivant) ; réparer la version installée ne remplace plus la version gardée ; un exe
  renommé (`Aria-X (1).exe`) propose l'installation au lieu de demander de décompresser.
- **« Annuler » à la proposition d'installation** : le dossier de données n'est plus créé avant la réponse, et le profil
  que WebView2 y a posé pour la fenêtre est retiré, s'il n'y a rien d'autre.
- **Lancement** : l'exe d'un zip décompressé, lancé pendant que l'appli est ouverte, le dit et demande de la quitter
  d'abord, au lieu de ramener l'ancienne fenêtre sans un mot.
- **Démarrage avec Windows** : cocher la case ne fige plus la fenêtre d'une appli élevée en permanence.
- **Téléchargement** : un transfert qui ne reçoit plus rien pendant 20 s est coupé, et « Annuler » reprend la main ; le
  partiel reste pour la reprise.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #357 | Journal : les champs inconnus d'un ancien journal sont gardés. Pour Aria Cockpit |
| #358 | Réglages et récents : un verrou pour lire, changer, écrire |
| #359 | Installation : fichiers retirés, version gardée et exe renommé |
| #362 | Démarrage avec Windows : la commande ne fige plus la fenêtre |
| #363 | Téléchargement : un transfert qui cale est coupé et s'annule |
| #361 | Lancement : un zip lancé pendant que l'appli est ouverte dit de la quitter |
| #360 | Installation : « Annuler » ne laisse rien dans les données. Pour Aria Cockpit |

### À reporter dans les applis

**Socle commun** : aucun fichier ne change.

**Code de l'appli**, facultatif : pour changer un réglage depuis Rust, passe par `Reglages::modifier(&dossier, |reglages| …)`
(décrit dans `socle/LISEZ-MOI.md`) : `Reglages::charger` suivi de `enregistrer` laisse passer une écriture entre les
deux. Une appli qui construit elle-même une `journal::Operation` ajoute son nouveau champ `autres` ; aucune du modèle ni
du squelette ne le fait.

**Recette** : ni la proposition d'installation (« Annuler », zip lancé pendant que l'appli tourne), ni le gel de la
fenêtre au démarrage avec Windows, ni la coupure d'un transfert n'ont été essayés dans une appli construite : les tests
du socle couvrent la logique, pas la fenêtre. À jouer dans Windows Sandbox. Là où « Monter le socle » ne s'ouvre pas
(#349), la montée se fait à la main.

## v2.16.1

Trois corrections, dont deux dans `tools\icone.ps1`. La PR « Monter le socle » suffit à la troisième ; `tools\icone.ps1`
se reprend à la main.

- **Aperçu GitHub** : `tools\icone.ps1` écrit toute la promesse de l'appli, en réduisant le corps (30, 26, 22) jusqu'à
  sept lignes. Plus longue, elle est coupée par « … » et le script le dit : raccourcis-la dans `docs\FICHE.md`.
- **Icône sans Edge** : `tools\icone.ps1` rend aussi avec Google Chrome ou Brave quand Microsoft Edge manque, et dit
  lequel il prend. Sans aucun des trois il s'arrête en le disant : `msedgewebview2.exe` et Opera GX ne rendent rien.
  Un PC sans navigateur de ce genre, Windows Sandbox compris, ne refait toujours pas l'icône (#150 reste ouverte).
- **Écriture des fichiers** : un fichier de l'utilisateur réécrit (`fichiers::reecrire`, `sauvegardes::restaurer`) ne
  détruit plus un `<nom>.tmp` posé à côté : le fichier provisoire est toujours neuf, et retiré si l'écriture échoue.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #347 | Icône : toute la promesse sur l'aperçu GitHub. Pour Aria Cockpit et Aria Plume |
| #348 | Icône : Google Chrome ou Brave quand Edge manque. Pour Aria Vault, Aria Cockpit et Aria Plume |
| #355 | Écriture des fichiers : un provisoire toujours neuf |

### À reporter dans les applis

**Socle commun** : aucun fichier ne change.

**Fichiers de la stack, à reporter à la main** : `tools\icone.ps1`, le script entier (#347, #348). Une appli à la
promesse longue le relance ensuite (`.\tools\icone.ps1`) et redépose `docs/apercu-github.png` dans les réglages du
dépôt (Social preview, à la main).

**Recette** : le rendu avec Edge et avec Chrome a été joué sur la CI des squelettes ; Brave n'a pas été essayé. L'écriture
des fichiers est couverte par les tests du socle, sans essai dans une appli construite.

## v2.16.0

Quatre manques signalés par Aria Plume. La PR « Monter le socle » suffit à une appli qui ne s'en sert pas ; publier
d'autres fichiers à côté de son zip demande de reporter trois fichiers à la main.

- **Désinstallation** : une appli déclare ce qu'elle a posé hors de son dossier (`Appli::a_la_desinstallation`) ;
  « Désinstaller » l'annonce, le retire et le note, étape par étape.
- **Fichiers en plus dans la release** : une appli les nomme dans `tools\release-en-plus.txt` ; ils sont joints au
  brouillon avec leur `.sha256` et leur attestation.
- **Moteur** : `fenetre::installation::est_eleve()` dit si l'appli tourne en administrateur, sans la fonction `droits`.
- **Création d'une appli** : un port déjà inscrit pour elle dans le registre est accepté.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #340 | Tests du modèle : la copie d'essai ne prend que les fichiers du dépôt |
| #341 | Désinstallation : l'appli retire aussi ce qu'elle a posé hors de son dossier. Pour Aria Plume, Aria Portail et Aria Cockpit |
| #343 | Release : une appli peut joindre des fichiers en plus de son zip. Pour Aria Plume |
| #344 | Création : le port déjà inscrit pour l'appli créée est accepté. Pour Aria Plume |
| #345 | Moteur : une appli sans la fonction droits sait si elle tourne en administrateur. Pour Aria Plume |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard (`docs/CONTRAT.md`,
`docs/RECETTE.md`, `tools/nettoyer.ps1`, `tools/publier.ps1`, `tools/release-en-plus.ps1`, qui est nouveau, et
`tools/socle.txt`). `publier.ps1` exige désormais que le zip porte le nom du dépôt et refuse un brouillon qui porte un
fichier non déclaré.

**Fichiers à marqueurs, à reporter à la main**, seulement pour publier des fichiers en plus : `tools/empaqueter.ps1`,
`.github/workflows/release.yml` et `build.ps1`, qui vide aussi `.work\en-plus`. Reprends le socle commun d'abord :
`empaqueter.ps1` appelle `tools\release-en-plus.ps1`.

**Code de l'appli**, facultatif : déclare chaque retrait à la désinstallation (« Retirer à la désinstallation ce que
l'appli a posé », dans `socle/LISEZ-MOI.md` du modèle) et retire le bouton ou la phrase du README qui en tenait lieu.
Une appli qui lance un moteur sans la fonction `droits` passe `fenetre::installation::est_eleve()` à
`moteurs::a_lancer`, à la place de son propre appel à Windows.

**Recette** : une appli qui déclare des retraits joue la case qui les concerne. Ni les retraits ni les fichiers en plus
n'ont encore été essayés dans une appli.

## v2.15.0

Une option pour les applis élevées qui doivent livrer une bibliothèque, et un correctif du journal. La PR « Monter le
socle » suffit ; rien ne change pour une appli qui ne déclare aucune bibliothèque.

- **Bibliothèques livrées** : une appli élevée en permanence peut livrer à côté de son exe la bibliothèque d'un pilote,
  déclarée par son nom et son SHA-256 (`Appli::dll_livrees`) et chargée par `droits::charger_dll_livree` (décision
  0020). La garde d'élévation n'accepte qu'elle, et une mise à jour retire celle que la nouvelle version ne livre plus.
- **Journal** : sur une installation neuve, le premier réglage changé y laisse aussi sa ligne.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #334 | Droits : une appli élevée peut livrer des bibliothèques déclarées (décision 0020). Pour Aria Shield |
| #338 | Journal : le premier réglage changé y va aussi. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard (`docs/CONTRAT.md`,
`docs/RECETTE.md`, `docs/decisions/0020-bibliotheques-livrees.md`, `docs/decisions/LISEZ-MOI.md`, `tools/socle.txt`).

**Code de l'appli**, facultatif : pour livrer une bibliothèque, suis « Livrer une bibliothèque » dans
`socle/LISEZ-MOI.md` du modèle.

**Recette** : une appli qui livre une bibliothèque joue la case « Bibliothèques livrées » sur un compte dont
l'interface n'a pas les droits ; ce parcours n'a pas encore été essayé dans le modèle.

## v2.14.0

Deux protections pour les données de l'utilisateur et une option pour le fond animé. La PR « Monter le socle » suffit ;
rien ne change pour une appli qui n'utilise pas la nouvelle option.

- **Réglages d'une ancienne version** : un `reglages.json` sans numéro de format est sauvegardé avant sa première
  réécriture. Après une reprise reportée, les clés de l'ancienne version disparaissaient sans copie.
- **Réglages privés** : avec `Appli::diagnostic_sans_reglages_propres`, le journal ne note plus que le nom d'un réglage
  de l'appli qui change, ni sa valeur ni les clés qu'il contient. Les lignes déjà écrites restent dans `journal.json`.
- **Décor du fond** : un motif peut porter `motif.decor`, dessiné une fois par image sous les éléments (voir
  `socle/LISEZ-MOI.md`, « Motif du fond animé »).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #326 | Réglages : un fichier sans numéro de format est sauvegardé avant d'être réécrit. Pour Aria Shield |
| #327 | Réglages privés : le journal n'en note que les noms. Pour Aria Shield |
| #329 | Fond animé : un motif peut avoir un décor fixe, dessiné sous les éléments. Pour Aria Shield |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard (`docs/CONTRAT.md`).

**Code de l'appli**, facultatif : une appli aux réglages privés qui écrivait `reglages.json` sans passer par
`enregistrer`, pour garder ses valeurs hors du journal, peut y revenir. Un outil en ligne de commande de l'appli qui
enregistre des réglages appelle d'abord `reglages::declarer_prives()`.

## v2.13.3

Trois correctifs : le diagnostic ne laisse plus sortir le nom du compte Windows, la saisie d'un raccourci suit la
disposition du clavier, et les permissions écrites à la compilation ne restent plus non suivies. La PR « Monter le
socle » suffit pour les deux premiers ; le troisième se reporte à la main.

- **Diagnostic** : « Exporter le diagnostic » masque aussi le chemin du profil écrit avec des barres doublées (réglages,
  journal) ou obliques. Une appli qui garde un dossier dans ses réglages laissait passer le nom du compte.
- **Raccourcis** : en AZERTY, Ctrl+Alt+A enregistrait Ctrl+Alt+Q et Ctrl+Alt+M était refusé. Une combinaison mal
  enregistrée avant cette version reste telle quelle : elle se ressaisit dans les Paramètres.
- **Restauration** : après celle de `reglages.json`, les raccourcis et les fichiers récents suivent les réglages
  restaurés, sans redémarrer.
- **Gabarit** : `appli/permissions/autogenerated/` est ignoré par git ; une permission écrite à la main dans
  `appli/permissions/` reste suivie.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #317 | Diagnostic : le profil est masqué aussi dans le JSON des réglages |
| #318 | Raccourcis : la lettre suit la disposition du clavier, et une restauration les réapplique |
| #320 | Gabarit : les permissions générées par tauri-build sont ignorées. Pour Aria Shield |

### À reporter dans les applis

**Fichiers à marqueurs, à reporter à la main** : ajoute la ligne `appli/permissions/autogenerated/` au `.gitignore` de
l'appli. Une appli qui ignore tout `appli/permissions` peut resserrer sa ligne sur ce sous-dossier.

**Gestes à la main** : une appli qui suit déjà ces fichiers lance, après avoir ajouté la ligne,
`git rm -r --cached appli/permissions/autogenerated`.

## v2.13.2

Deux protections pour les données de l'utilisateur, trouvées à la relecture du socle : la reprise des données d'une
ancienne version ne se joue plus deux fois, et le rangement de l'ancienne version ne vide plus un dossier à moitié. La
PR « Monter le socle » suffit, sans rien à reporter dans l'appli.

- **Reprise des données** : elle passe après le verrou d'instance unique, donc un second double-clic pendant la copie ne
  la rejoue plus ; une copie qui échoue est retirée, la reprise est retentée au lancement suivant, et l'échec est dit
  dans une boîte de dialogue (pas pour un lancement silencieux à l'ouverture de session).
- **Rangement de l'ancienne version** : un renommage refusé (fichier ouvert, destination prise) ne supprime plus rien,
  le reste est dit « non rangé » et reste entier ; d'un disque à l'autre, un reste qui contient un lien n'est pas
  déplacé, et rien n'est supprimé avant que la copie soit complète.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #313 | Reprise des données : après l'instance unique, sans copie partielle, et dite en cas d'échec |
| #312 | Ancienne version : un rangement refusé ne supprime plus rien |

### À reporter dans les applis

Rien : la PR « Monter le socle » suffit.

## v2.13.1

Une désinstallation ne peut plus effacer des données qu'on avait renoncé à supprimer, et une appli élevée s'installe
enfin sur un Windows qui donne « Modification » aux comptes connectés sur `C:\`. La PR « Monter le socle » suffit pour
le code ; le contrôle du zip de `publier.ps1` se reporte à part.

- **Données** : cocher « Supprimer aussi mes données », répondre « Plus tard », puis désinstaller sans la case : les
  données restent, comme la fenêtre le dit. Avant, elles étaient effacées à la fermeture.
- **Installation d'une appli élevée** : le droit de supprimer la racine du disque ne compte plus, elle ne se supprime
  ni ne se renomme ; les autres droits y restent refusés.
- **Textes d'une appli élevée** : l'installation, les Paramètres et la désinstallation disent le vrai dossier.
- **Publication** : le contrôle du zip accepte les chemins que l'appli déclare dans `tools/zip-en-plus.txt`.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #291 | Installation : le droit de supprimer la racine du disque n'empêche plus d'installer. Pour Aria Cockpit |
| #293 | Appli élevée : l'installation et les Paramètres disent le vrai dossier. Pour Aria Cockpit |
| #295 | Désinstallation : un effacement des données abandonné n'a plus lieu |
| #298 | Publication : le contrôle du zip accepte les chemins que l'appli déclare. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard (`tools/publier.ps1`,
`CONTRIBUTING.md`, `docs/CONTRAT.md`).

**Gestes à la main** : une appli dont le zip livre exprès un fichier hors de `fichiers.txt`, ou dans un sous-dossier,
crée `tools/zip-en-plus.txt` : un chemin par ligne, écrit depuis le dossier du zip.

## v2.13.0

Une version se prépare désormais en une commande, et son brouillon est contrôlé avant publication. Une version d'essai
installée garde son numéro, et deux retouches touchent l'installation et le thème. La PR « Monter le socle » suffit pour
le code ; les fichiers communs et le README se reportent à part.

- **Préparer une version** : `tools/preparer-version.ps1` monte le numéro, les verrous, les licences, les notes et le
  CHANGELOG, sans rien committer ; `-Montrer` fait l'essai à blanc.
- **Contrôler le brouillon** : `tools/publier.ps1 -Publier` compare le zip à `fichiers.txt` et contrôle le manifeste de
  l'exe ; avec `-Secrets`, l'exe est lancé dans un profil jetable.
- **Installation** : une version d'essai `X.Y.Z-essai.N` est reconnue ; une version sans numéro lisible n'est plus
  appelée « precedente » et son dossier de mise de côté est dit.
- **Thème** : les zones de texte sont habillées comme les autres champs, et une liste ne dépasse plus de son conteneur.
- **Smart App Control** : là où il est actif, un exe non signé est refusé ; le README et la recette le disent.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #278 | Installation : l'ancienne version est nommée et située correctement. Pour Aria Studio |
| #279 | Thème : les zones de texte sont habillées, une liste ne déborde plus. Pour Aria Studio |
| #284 | `tools/preparer-version.ps1` (socle commun) et contrôles de `tools/publier.ps1` avant publication |
| #285 | README du modèle : l'encadré dit ce que le modèle fournit aujourd'hui |
| #287 | Installation : une version d'essai installée garde son numéro. Pour Aria Atrium |
| #288 | README et recette : le contrôle intelligent des applications bloque un exe non signé |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard, et ajoute
`tools/preparer-version.ps1`, qui est nouveau.

**Fichiers à marqueurs, à reporter à la main** : dans le `README.md`, « Si ça ne marche pas », la ligne « Le contrôle
intelligent des applications bloque l'exe ».

**Recette** : dans Windows Sandbox, coupe le contrôle intelligent des applications dans le bac seulement ; l'essai ne
dit alors rien d'un PC où il est actif.

## v2.12.1

Une page qui suit une opération longue d'une appli élevée ne vide plus le journal. La PR « Monter le socle » suffit.

- **Processus élevé** : `droits::interroger_eleve` relit un état sans ligne au journal quand il réussit, et sans jamais
  faire apparaître une demande de Windows (décision 0019).
- **Guide** : un journal d'ancien format se convertit avant `fenetre::lancer`.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #274 | Cœur : `droits::interroger_eleve`, décision 0019 ; les décisions 0018 et 0019 rejoignent le socle commun. Pour Aria Cockpit |
| #276 | Guide : ce qu'il advient d'un journal d'ancien format à l'installation. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**Code de l'appli**, élevée en permanence seulement : ce qui relit un état en boucle passe par
`droits::interroger_eleve`, après un premier `demander_eleve`.
## v2.12.0

Une appli élevée en permanence s'ouvre enfin sur un poste avec le contrôle de compte : son interface tourne sans les
droits, et un processus élevé à part fait ce qui les exige (décision 0018). Les retours d'Aria Studio, Cockpit et Atrium
sur l'installation, la publication et les fenêtres sont réglés. Pour une appli sans droits permanents, la PR « Monter
le socle » suffit.

- **Appli élevée** : interface sans droits, processus élevé à liste fermée ; installation, mise à jour, désinstallation
  et tâche de démarrage par une copie élevée.
- **Installation** : « Annuler » ne touche plus au journal et la préparation de l'appli attend l'accord.
- **Publication** : la touche Entrée ne confirme plus ni le tag ni la publication.
- **Fenêtres** : le focus reste dans le dialogue ouvert, et un message long reste dans son cadre.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #248 | `tools/essai-profil.ps1` (socle commun) : lignes du journal comptées juste sous PowerShell 5.1, profil supprimé même tenu par WebView2 |
| #253 | Interface : un dialogue garde le focus et le rend à sa fermeture |
| #255 | Décision 0018 : dans une appli élevée, l'interface tourne sans droits |
| #257 | Fenêtre : un message long reste dans son cadre. Pour Aria Atrium |
| #261 | Cœur : le canal entre l'interface et le processus élevé (tube nommé, liste fermée d'opérations) |
| #266 | `tools/publier.ps1` : la confirmation demande de taper le numéro de version. Pour Aria Cockpit |
| #267 | Cœur : rien au journal ni de l'appli avant l'accord d'installer ; un journal illisible est gardé sous `journal.illisible.json`. Pour Aria Studio |
| #268 | Cœur : le processus élevé (`Appli::operations_permanentes`, `droits::demander_eleve`) |
| #269, #270 | Cœur : installation, mise à jour et désinstallation d'une appli élevée par une copie élevée |
| #271 | Cœur, squelette et contrat : l'interface d'une appli élevée tourne sans les droits ; le manifeste administrateur disparaît. Pour Aria Cockpit |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**À la main**, fichiers du squelette, toutes les applis : retire `appli/administrateur.manifest` et, dans
`appli/build.rs`, le bloc qui l'applique.

**Code de l'appli**, élevée en permanence seulement :

- déclare ce qui exige les droits par `.operations_permanentes(liste, a_l_arret)` et demande-le par
  `fenetre::droits::demander_eleve` : les commandes de l'interface ne les ont plus (`socle/LISEZ-MOI.md`) ;
- chaque opération valide ses valeurs et reste sans danger quel que soit le demandeur ; un réglage de l'utilisateur
  s'écrit sous `HKEY_USERS\<sid du client>` ;
- le canal n'a ni avancement ni annulation : une opération longue attend une version suivante.

**Recette**, élevée en permanence : sur un poste avec le contrôle de compte, installer, ouvrir, faire une opération
élevée, cocher « Démarrer avec Windows », désinstaller. La CI ne peut pas le jouer.
## v2.11.0

Une appli élevée en permanence fonctionne de bout en bout, WebView2 parle moins à Microsoft, et les retours d'Aria
Studio et d'Aria MD sur les outils et le contrat sont réglés.

- **Appli élevée** : manifeste administrateur dans le squelette, lancement protégé, désinstallation du dossier entier.
- **WebView2** : SmartScreen et correcteur orthographique coupés.
- **Publication** : une release publiée n'est plus annoncée en échec, et les cases « Avant le tag » sont rappelées.
- **Essais** : un profil jetable sans les clés du compte, et un relevé des connexions.
- **Journal** : le contrat dit qu'une appli n'y écrit rien de privé.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #189 | Cœur et squelette : appli élevée en permanence (`fenetre::proteger_lancement`, manifeste, bibliothèques chargées depuis `System32`, désinstallation). Pour Aria Cockpit |
| #226 | Cœur, interface et outil : SmartScreen et correcteur coupés, `tools/connexions.ps1` (socle commun). Pour Aria MD |
| #237 | `tools/publier.ps1` : une publication normale n'est plus annoncée en échec alors qu'elle a réussi (le tag de la dernière release était mal lu), relectures plus espacées, et `-Oui` pour une console non interactive. Pour Aria Studio |
| #238 | Contrat, « Diagnostic » : les lignes de journal d'une appli sont recopiées telles quelles, elle n'y écrit rien de privé |
| #239 | `tools/essai-profil.ps1` (socle commun) : lance l'exe dans un profil jetable sans reprendre les clés du compte. Venu d'Aria Studio |
| #243 | `tools/connexions.ps1` : relevé par `netstat`, plus serré, annoncé comme un échantillonnage. Pour Aria MD |
| #244 | `tools/publier.ps1` rappelle les cases « Avant le tag » de la recette avant de demander la confirmation. Pour Aria MD |

### À reporter dans les applis

**Socle commun** : reprends les fichiers que `.\tools\verifier-socle.ps1` signale en retard.

**À la main**, fichiers du squelette :

- toutes les applis : `spellcheck="false"` sur `<html>` dans `interface/index.html`, et l'option
  `/DEPENDENTLOADFLAG:0x800` de `appli/build.rs` ;
- une appli élevée en permanence : `appli/administrateur.manifest`, `ELEVEE_EN_PERMANENCE` dans `appli/build.rs`,
  `fenetre::proteger_lancement();` en première ligne de `main` et `.elevee_en_permanence()` ;
- relis ce que tes propres lignes de journal disent de l'utilisateur.

## v2.10.0

Deux protections dont Aria Studio a besoin pour passer sur la fenêtre du socle, et qu'une autre appli peut reprendre.
Rien ne change pour qui ne les demande pas : une appli passe de la v2.9.0 à la v2.10.0 par la PR « Monter le socle »,
sans toucher à son code.

- **Diagnostic** : une appli peut déclarer ses réglages privés ; il n'en donne alors que les noms.
- **Désinstallation** : les dossiers gardés peuvent dépendre des réglages, et l'appli peut refuser d'effacer en disant
  pourquoi. Un dossier gardé se reconnaît quelle que soit la casse, accents compris.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #221 | Cœur : `Appli::diagnostic_sans_reglages_propres()` masque les valeurs des réglages propres, y compris dans les lignes « réglages » du journal. Pour Aria Studio |
| #222 | Cœur et interface : `Appli::garder_selon(fonction)` calcule les dossiers que l'effacement garde, relus à l'ouverture du dialogue, à la désinstallation et au moment d'effacer ; une erreur refuse l'effacement. Contrat. Pour Aria Studio |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md`, à reprendre tel quel du modèle.

**Code de l'appli**, seulement pour une appli concernée :

- des réglages propres qui disent quelque chose de l'utilisateur (mots, phrases, favoris, chemins) :
  `.diagnostic_sans_reglages_propres()`. Les autres lignes du journal restent recopiées telles quelles : n'y écris pas
  une valeur privée ;
- des dossiers à garder qui dépendent des réglages : `.garder_selon(…)`, avec une erreur dès que l'appli ne peut pas les
  distinguer sans risque.

## v2.9.0

Une protection pour toutes les applis : une commande ajoutée au socle ne peut plus prendre, sans rien dire, la place
d'une commande d'appli de même nom, comme la v2.7.0 l'a fait chez Aria MD. S'y ajoutent les retours d'Aria Cockpit,
d'Aria Etabli et d'Aria MD, et ce dont Aria Studio a besoin pour passer sur le socle. Une appli passe de la v2.8.x à la
v2.9.0 par la PR « Monter le socle », sans rien changer à son code si elle appelle le socle par les fonctions du paquet
`aria-interface` (voir plus bas).

- **Cœur** : commandes du socle préfixées, réglages de l'appli qui ne s'écrasent plus, ancienne version mise de côté
  entière à l'installation, recherche de mise à jour ratée notée au journal.
- **Interface** : une page s'ouvre toujours en haut ; « Vérifier maintenant » dans les Paramètres.
- **En option** : page d'ouverture au choix, assistant propre à l'appli, pastille qui montre une part remplie.

La v2.8.1 n'est jamais sortie : sa correction est ici.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #206 | Interface : une page s'ouvre toujours en haut, même quand la précédente avait défilé (#205). Demandé par Aria Cockpit |
| #210 | Tests du modèle : celui du journal et des plantages ne dépend plus des autres, il échouait parfois sur la CI (#179) |
| #211 | Cœur : une recherche de mise à jour qui échoue au lancement se note au journal avec sa cause, sans rien montrer (#208). Contrat et recette. Constat d'Aria MD |
| #212 | Socle commun : `tools\vitrine.ps1` lit juste les accents de GitHub dans une console qui n'est pas en UTF-8 (#209). Constat d'Aria Etabli |
| #213 | Réglages : la fenêtre n'écrit que ce qu'elle a changé ; ce que l'appli enregistre de son côté dans `reglages.json` ne s'écrase plus. Pour Aria Studio |
| #214 | Installation : une version que le socle n'a pas installée (un `programme\` sans `fichiers.txt`) part entière dans `programme.precedent\`, sans rien supprimer ; une installation ratée la remet en place. Pour Aria Studio |
| #215 | Interface : `accueil` de `Fenetre` choisit la page d'ouverture ; `ouvrirAssistant` remplace l'assistant du socle par celui de l'appli. Pour Aria Studio |
| #216 | Paramètres : « Vérifier maintenant » cherche une nouvelle version à la demande, et le bandeau revient même rangé par « Plus tard ». Interface : `remplissage` sur une pastille, de 0 à 1, teinte son fond en bleu. Pour Aria Studio |
| #219 | Cœur et interface : toutes les commandes du socle portent le préfixe `socle_`, et un test l'impose (#218). Les fonctions Rust et celles du paquet `aria-interface` gardent leur nom. Constat d'Aria MD et d'Aria Studio |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md`, `docs/RECETTE.md` et
`tools/vitrine.ps1`, à reprendre tels quels du modèle.

**Code de l'appli** :

- une appli qui appelle une commande du socle par son nom (`invoke('lire_reglages')`), ou l'autorise dans ses capacités
  (`allow-lire-reglages`), passe par la fonction d'`aria-interface`, ou ajoute le préfixe (`socle_lire_reglages`,
  `allow-socle-lire-reglages`). Aucune appli connue n'est dans ce cas ;
- une appli ne nomme jamais ses propres commandes `socle_…` ;
- **Aria MD** n'a plus besoin de renommer `ouvrir_lien` ; les noms déjà changés peuvent le rester.

**Contournement à retirer**, une fois le socle monté : **Aria Cockpit**, le repère caché qui remonte la page.

**Recette** : ouvrir l'appli hors ligne, et lire au journal « recherche impossible ».

## v2.8.0

Ce que les applis ont vu à l'usage (Aria Atrium, Aria Cockpit, Aria Etabli, Aria MD et Aria Vault), surtout à
l'affichage : pastilles sous les boutons de la fenêtre, chemins longs, dialogue hors de l'écran, fenêtre basse,
sous-onglets. Rien ne casse : une appli passe de la v2.7.x à la v2.8.0 par la PR « Monter le socle » et reçoit ces
corrections sans rien faire. Les contournements qu'elle avait posés peuvent partir (voir plus bas).

- **Interface** : la barre du haut, les dialogues, le Journal, le menu latéral, les pages pleine hauteur, les
  sous-onglets et la ZoneDepot tiennent dans la fenêtre, jusqu'à 900 × 600 ; le banc de rendu le vérifie.
- **En option** : page `serree`, `Panneau titreCache`, `Appli::avertir_ancienne_version`.
- **Release** : elle se construit à partir d'un état propre, sans restaurer aucun cache de dépendances ; elle peut
  prendre quelques minutes de plus. Les tests de CI gardent le leur.
- **Applis élevées en permanence** (décision 0017) : la suite du code, qui ne sert pas encore. Il manque le manifeste
  administrateur : n'appelle pas `Appli::elevee_en_permanence()` avant la version qui l'apportera.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #181 | Cœur, décision 0017 : `Appli::elevee_en_permanence()` (fonction `droits`). Programme, mises à jour, version gardée et dossier de WebView2 dans `%ProgramFiles%\Aria-<Nom>`, droits de ce dossier contrôlés, variables `WEBVIEW2_*` ignorées, jonctions créées sans droits non suivies. Contrat mis à jour. Pour toutes les applis : l'effacement des données appelle `ping` et `cmd` par leur chemin entier |
| #182 | CI : `release.yml` prend ses outils d'un bloc à part (`_socle/outils-release.txt`), sans cache ; `socle-release.yml` n'en restaure plus non plus ; `tools\tester.ps1` vérifie les deux, et que tests et release installent les mêmes outils |
| #183 | Cœur, décision 0017 : « Démarrer avec Windows » d'une appli élevée en permanence pose une tâche planifiée aux privilèges les plus élevés, que la désinstallation retire. Les autres applis gardent leur entrée de `Run` |
| #190 | Gabarit de PR : le mot-clé qui ferme une issue s'écrit sans accents graves, sinon GitHub ne la ferme pas. Constat d'Aria Etabli |
| #191 | Dépendances : serde 1.0.230 et pin-project-lite 0.2.19 ; les versions d'avant ont été retirées de crates.io. Constat d'Aria Cockpit |
| #192 | Interface : quand la place manque, les pastilles de la barre du haut se resserrent (sans le détail, puis le point seul, le reste dans l'infobulle) au lieu de passer sous Réduire, Agrandir et Fermer ; le chemin garde sa place (#148). Changer de page efface la ligne d'état. Constat d'Aria Atrium, d'Aria Cockpit et d'Aria Vault |
| #193 | Interface : un chemin long passe à la ligne (Journal, Paramètres, « Premiers pas ») ; un dialogue reste dans la fenêtre et passe devant le bandeau de mise à jour (#142). Cœur : les chemins des sauvegardes s'affichent sans le préfixe de Windows (`donnees::chemin_lisible`). Constat d'Aria Atrium, d'Aria Cockpit et d'Aria MD |
| #194 | Interface : `Panneau etire` (220 px) et `ZoneDepot etire` (280 px) gardent une hauteur plancher, la page défile en dessous ; le contenu de l'appli dans le menu latéral garde 140 px, et le menu se resserre dans une fenêtre basse ; le contenu d'une `ZoneDepot` s'espace comme celui de la page. Constat d'Aria MD, d'Aria Atrium et d'Aria Etabli |
| #200 | Interface : le nom d'un sous-onglet tient sur une ligne, les onglets en trop passent à la rangée suivante, plus de barres épaisses autour du fond (#199). Constat d'Aria Atrium |
| #201 | Interface : `serree` sur une page réduit ses marges ; `titreCache` sur un `Panneau` ne laisse son titre qu'aux lecteurs d'écran. Cœur : `Appli::avertir_ancienne_version`, une phrase de l'appli dans le dialogue « Ranger l'ancienne version ». Demandé par Aria MD et Aria Atrium |
| #204 | Interface : sur une page qui défile, le message de la ligne d'état reste en vue en bas de la zone, une erreur dans un cadre rouge (#203). Demandé par Aria Cockpit |

### À reporter dans les applis

**Socle commun** : `.\tools\verifier-socle.ps1` signale en retard `docs/CONTRAT.md` et
`.github/pull_request_template.md`, à reprendre tels quels du modèle.

**Workflow `release.yml`** (fichier à marqueurs, que `verifier-socle.ps1` ne compare pas et que la PR « Monter le
socle » ne touche pas) : à faire à la main dans chaque appli sur `rust-tauri`, par une PR :

- dans l'étape `actions/setup-node`, sous `with:`, ajouter `package-manager-cache: false` ;
- retirer l'étape `Swatinem/rust-cache` avec son bloc `with:`.

`tests.yml` ne change pas.

**Contournements à retirer**, une fois le socle monté :

- **Aria Atrium** : les règles `.onglets` et `.onglet span` de la page Réglages, et l'ajustement voisin du volet droit ;
- **Aria Etabli** : le bloc `.pile` de `Inspecter.svelte` ;
- **Aria MD** : les règles qui visent `main .page` et le titre du Panneau de l'éditeur, remplacées par `serree` et
  `titreCache` ;
- **Aria Cockpit** : ce que l'appli a posé pour montrer le message sur une page longue ;
- **Aria Vault** : la limite à deux pastilles (PR ZedjeK/Aria-Vault#65), si elle veut en montrer plus.

**Code de l'appli** :

- une page `pleineHauteur` dont un bloc, entre la page et un `Panneau etire`, porte `min-height: 0` n'a pas la hauteur
  plancher : retirer cette règle, ou donner au bloc sa propre hauteur minimale ;
- une appli issue d'une refonte dont l'ancienne version ne se lancera plus une fois rangée le dit :
  `.avertir_ancienne_version("…")` dans son `main.rs` ;
- une appli qui appelle `fenetre::demarrage_auto::est_actif()` lui passe son dossier : `est_actif(&etat.dossier)`.

**Recette** : regarder chaque page à 900 × 600, taille en pixels logiques (1125 × 750 pixels sur un écran à 125 %),
pendant une tâche longue si l'appli en a.

## v2.7.0

Les retours des refontes d'Aria MD, d'Aria Vault et d'Aria Pilote, et la vitrine GitHub des applis. Rien ne casse :
une appli passe de la v2.6.x à la v2.7.0 par la PR « Monter le socle » et garde son comportement. Trois changements lui
arrivent d'eux-mêmes : la cartouche du menu latéral passe à 64 px, un chemin accordé se vérifie aussi sur le disque, et
`Aria-<Nom>.exe --quitter` ferme l'appli ouverte. Le reste attend qu'une appli s'en serve.

- **Release** : le tag et la publication passent par `tools\publier.ps1`, qui refait les contrôles ; la PR « Monter
  le socle » ne se perd plus quand GitHub refuse de l'ouvrir ; les versions d'essai s'empaquettent ; la vitrine (README,
  capture, sujets du dépôt) se tient d'après la fiche et se signale avant le tag.
- **Interface** : page unique, page pleine hauteur, menu déroulant, réglages de l'appli dans les Paramètres, fichiers
  récents.
- **Cœur** : alerte quand un service ne redémarrera pas avec Windows, rangement de l'ancienne version proposé à
  l'ouverture, module `liens`, téléchargement avec un jeton, et la première brique de la décision 0017 (une appli
  élevée en permanence s'installe dans `%ProgramFiles%`).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #151 | Socle commun : `tools\publier.ps1`. `-Version X.Y.Z` contrôle la branche par défaut (propre, identique à GitHub), la version, les notes, l'absence du tag et le check `tests` du commit, pose le tag annoté sur ce SHA, suit les runs du tag et affiche le brouillon ; `-Publier` vérifie les fichiers joints (empreinte recalculée, attestation de provenance), publie, puis relit `releases/latest`. Une version d'essai part en préversion, `-Prerelease` y envoie aussi une version normale ; `-WhatIf` fait les contrôles seuls. Dans le dépôt modèle, la version est celle du socle et les notes la section de ce journal |
| #152 | « Monter le socle » : quand GitHub refuse d'ouvrir la PR (Actions sans le droit de créer des PR), une issue dit pourquoi et comment faire, le job échoue avec la cause, et chaque passage suivant réessaie d'ouvrir la PR depuis la branche déjà poussée ; une PR fermée à la main n'est jamais rouverte. `tools\proteger-depot.ps1` signale ce réglage, sans le changer. Constat d'Aria MD |
| #153 | Recette : section « Avant le tag », l'exe de la version essayé par l'auteur (essai à blanc ou version d'essai) avant de poser `vX.Y.Z`. Constat d'Aria MD |
| #154 | Correctif : `tools\empaqueter.ps1` accepte `X.Y.Z-essai.N` ; une release d'essai ne pouvait pas sortir (#122) |
| #155 | Cœur : le bilan de désinstallation dit « aucune entrée » quand le démarrage avec Windows n'était pas inscrit, au lieu de « retiré ». Constat d'Aria MD |
| #157 | Cœur : `Aria-<Nom>.exe --quitter` ferme l'appli ouverte comme « Quitter », par l'instance unique, et le note au journal ; sans appli ouverte, ce lancement s'arrête seul, sans fenêtre. `tester-squelettes.ps1` l'essaie sur l'exe compilé. Contrat, « Instance unique ». Proposé par Aria Vault |
| #158 | Cœur : `Appli::demarrage_attendu()`, pour un service qui doit reprendre à l'ouverture de session ; tant que « Démarrer avec Windows » est décoché, l'icône passe en orange, « ne démarrera pas avec Windows », après l'alerte propre à l'appli (`EtatIcone::avec_attention`). Proposé par Aria Vault |
| #159 | Cœur et interface : la fenêtre propose d'elle-même, une fois, de ranger l'ancienne version déclarée (témoin `cache\ancienne-version-proposee`, commande `ancienne_version_proposee`), pas par-dessus l'assistant ni la mise à jour. Recette : une refonte déclare `Appli::ancienne_version` avec les restes relevés sur un poste. Restes typiques dans « Ranger l'ancienne version ». Proposé par Aria Vault |
| #161 | Décision 0017 : une appli dont la fiche dit « droits administrateur en permanence » est élevée dès son lancement, s'installe dans `%ProgramFiles%\Aria-<Nom>` et démarre avec Windows par une tâche planifiée. Contrat, fiche et guide ; le code du socle vient par étapes |
| #162 | Registre : Aria Etabli passe sur `rust-tauri` ; son port 8350 est libéré (`docs/PORTS.md`, `docs/APPLIS.md`) |
| #163 | README : « Compiler soi-même » finit par ce qui est vrai (l'exe compilé n'est pas celui de la page des versions ; tag, `BUILDINFO.txt`, empreinte et attestation). Contrat (principe 4), CONTRIBUTING et gabarit de PR : le README décrit la version publiée, ce qui n'est pas sorti porte « À partir de la version qui suivra la X.Y.Z ». Recette, « Avant le tag » : capture à jour, données floutées. Retour de la vitrine d'Aria MD et d'Aria Vault |
| #164 | Socle commun : `tools\vitrine.ps1`, la vitrine GitHub d'après la fiche (description = promesse, site = dernière version, sujets du socle et de la fiche, sujets d'une ancienne stack retirés, image de partage signalée) ; fiche : « Topics GitHub » et « Capture du README » ; en-tête du README (badges, téléchargement, ancres, capture) |
| #165 | Interface : cartouche du menu latéral à 64 px pour toutes les applis (« ARIA » à 30 px, le nom à 14 px) ; `retour` de `Fenetre` cache la seule page de travail du menu, avec un bouton « Retour à … » dans le Journal et les Paramètres. Demandé par l'auteur |
| #166 | Sécurité : `fichiers::accorde` vérifie aussi le chemin sur le disque, jonctions et liens suivis ; une jonction posée dans un dossier choisi ne mène plus ailleurs. Remonté par Aria MD |
| #167 | `tools\verifier-release.ps1` : la vitrine « à regarder », sans bloquer (mention « À partir de la version qui suivra », lignes de plus de 120 caractères, sections du squelette, capture absente ou plus ancienne que la version précédente) |
| #168 | Interface : `MenuDeroulant`, un bouton qui ouvre une courte liste de choix, au clavier comme un menu de Windows, dans la couche du dessus. Proposé par Aria MD |
| #170 | Interface : snippet `parametres` de `Fenetre`, les panneaux de réglages propres à l'appli dans la page Paramètres, rangés sous `reglages.appli` (`ReglagesAppli`). Demandé par Aria MD |
| #171 | Module `fichiers` : `Appli::fichiers_recents()`, les derniers fichiers ouverts dans `recents.json`, réglage `fichiersRecents` (20 par défaut, 10, 20 ou 50 dans les Paramètres), dialogue `FichiersRecents` qui les rouvre. Seul un chemin accordé entre dans la liste. Demandé par l'auteur pour Aria MD |
| #172 | Module en option `liens` : `Appli::liens(&[hôtes])` et `ouvrirLien`, une page HTTPS d'un hôte déclaré dans le navigateur de l'utilisateur, l'adresse vérifiée en entier. Proposé par Aria Pilote |
| #173 | `telechargement::telecharger_avec_jeton` : le jeton d'une source à compte vers son seul hôte, jamais vers une redirection ailleurs ; sa valeur n'apparaît dans aucun message. Proposé par Aria Pilote |
| #174 | Cœur, module `reserve` (fonction `droits`) : dit pourquoi un dossier n'est pas réservé aux administrateurs (propriétaire, droits d'écriture, parent qu'on peut renommer, lien, jonction, partage réseau). Première brique du code de la décision 0017 ; rien ne l'appelle encore |
| #176 | Interface : page `pleineHauteur` (elle ne défile plus), `Panneau etire` et `ZoneDepot etire` qui prennent la hauteur qui reste ; l'intérieur d'un panneau étiré par une grille remplit sa hauteur, plus de bande du liseré (#147). Demandé par Aria MD |
| #177 | Socle commun : `tools\nettoyer.ps1`, la place des compilations (dossiers `target` de Cargo, `.work\sortie`, `.work\release`, `dist`), pour un dépôt ou tous les `Aria-*` d'un dossier, après accord ; jamais à travers une jonction. Proposé par Aria Vault |

### À reporter dans les applis

**Socle commun** : `tools/publier.ps1` est ajouté à `tools/socle.txt` ; `.\tools\verifier-socle.ps1` le signale absent
dans chaque appli, à reprendre tel quel du modèle. De même `tools/vitrine.ps1`, `tools/nettoyer.ps1` et
`docs/decisions/0017-appli-elevee-dossier-reserve.md` (nouveaux), puis `tools/proteger-depot.ps1`,
`tools/verifier-release.ps1`, `docs/RECETTE.md`, `docs/CONTRAT.md`, `CONTRIBUTING.md` et
`.github/pull_request_template.md`, que le même script signale en retard.

**README et fiche** (fichiers à marqueurs, que `verifier-socle.ps1` ne compare pas) : reprendre du squelette l'en-tête
de vitrine (badges, lien de téléchargement, capture une fois `docs/capture.png` faite), la fin de « Compiler
soi-même », et la ligne `recents.json` pour une appli qui garde des fichiers récents ; garder les lignes sous 120
caractères. Dans la fiche, ajouter « Topics GitHub » et « Capture du README ».

**Geste à faire dans chaque appli**, une fois la fiche à jour : `.\tools\vitrine.ps1 -Montrer`, puis
`.\tools\vitrine.ps1` ; poser l'image de partage à la main si le script la signale.

**Selon l'appli** : `retour="Retour à …"` pour une appli à une seule page ; `parametres` pour ses propres réglages ;
`Appli::fichiers_recents()` pour une appli à documents (Aria MD peut retirer son `appli/src/recents.rs`) ; la fonction
`liens` et `Appli::liens` pour une appli qui ouvre des pages web (son propre appel à `ShellExecuteW` disparaît, et ses
hôtes vont dans « Connexions sortantes ») ; `telecharger_avec_jeton` pour un téléchargement à compte (Aria Pilote peut
retirer le suivi des redirections à la main de `appli/src/huggingface.rs`) ; `pleineHauteur` et `etire` pour une page qui
remplit la fenêtre (Aria MD peut retirer ses règles qui visent `.page`, `.zone` et `.dedans`).

**Appli qui sert en arrière-plan et doit reprendre à l'ouverture de session** (un coffre, un service local) :
`.demarrage_attendu()` dans son `main.rs`, à décider avec sa fiche.

**Appli issue d'une refonte** : si elle ne déclare pas encore `Appli::ancienne_version`, relever sur un poste où
l'ancienne version a tourné ce qu'elle a laissé (exe, journal, entrée de `Run`, dossiers dans `AppData`) et le déclarer
(voir `socle/LISEZ-MOI.md`, « Ranger l'ancienne version »).

**Workflow « Monter le socle »** (fichier à marqueurs, que `verifier-socle.ps1` ne compare pas) : reprendre
`.github/workflows/monter-socle.yml` du modèle et retirer le bloc `MODELE:debut` … `MODELE:fin` (le `if:` qui écarte
le dépôt modèle, et son commentaire). À faire à la main dans chaque appli : la PR de montée ne touche pas ses
workflows.

**Geste à faire dans chaque appli**, une fois : `.\tools\proteger-depot.ps1` dit si Actions peut ouvrir des PR.
Sinon, au choix, autoriser ce droit (la commande est affichée) ou ouvrir à la main la PR que l'issue décrira. Une branche
`deps/socle-vX.Y.Z` restée sans PR (Aria MD et Aria JDR ont `deps/socle-v2.5.0`) se supprime à la main une fois la
montée faite :

```powershell
git push origin --delete deps/socle-v2.5.0
```

## v2.6.0

Ce que la refonte d'Aria Pilote a demandé au socle : une liste de travail dans le menu latéral, une page pleine, des
dossiers gardés à l'effacement des données, un fond par défaut choisi par l'appli ; le fond animé qui tournait encore
fenêtre réduite ; une fenêtre vide qui se dit enfin ; PSScriptAnalyzer dans les tests locaux. Rien ne casse : une appli
passe de la v2.5.x à la v2.6.0 par la PR « Monter le socle » et garde son comportement, avec en plus la pause du fond
fenêtre réduite et la détection de la fenêtre vide, qui n'attendent rien d'elle.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #138 | Interface et cœur : snippet facultatif `menu(page, outils)` de `Fenetre`, un contenu propre à l'appli dans le menu latéral, sous ses familles, avec son propre défilement ; le menu passe alors à 256 px et la famille du socle (Journal, Paramètres) descend en bas, sans titre. `Appli::fond_par_defaut(minimum, maximum)` pour le nombre d'éléments du fond au premier lancement. Contrat, « Menu latéral » et « Fond animé ». Demandé par Aria Pilote |
| #141 | Cœur et interface : `Appli::garder_a_l_effacement(&[(nom, pourquoi)])`, des dossiers du dossier de données que « Supprimer aussi mes données » garde (une ancienne version reprise sur place, des modèles lourds) ; le dialogue de désinstallation les nomme, la copie de fin n'efface plus alors que `cache\` en dernier. Une page de `Famille` peut se déclarer `pleine` et prendre toute la largeur. Contrat, « Désinstallation » et « Taille ». Demandé par Aria Pilote |
| #144 | Correctif : le fond animé tournait encore fenêtre réduite (WebView2 laisse `document.hidden` à faux). Le cœur annonce la fenêtre réduite, rangée ou ramenée (événement `visibilite`, commande `fenetre_affichee`) et le fond se met en pause ; il ne dessine plus que 30 images par seconde (`IMAGES_PAR_SECONDE`). Mesuré sur un exe du squelette : réduite, de 35 à 40 % d'un cœur à moins de 1 % ; affichée, charge divisée par deux à quatre. Constat d'Aria Pilote (#143) |
| #145 | Fenêtre vide détectée : l'interface s'annonce au cœur (`interface_montee`, « interface montée » au journal) ; sans ce signal 30 s après l'ouverture, ligne « plantage » et boîte de Windows ; les erreurs JavaScript vont au journal (`erreur_interface`, cinq par lancement). `tester-squelettes.ps1` attend ce signal de l'exe compilé. Le `tester.ps1` de la stack lance PSScriptAnalyzer à la version de `tests.yml`. Recette : le piège `freezePrototype`. Proposé par Aria Pilote |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.6.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : modifiés `docs/CONTRAT.md` et
`docs/RECETTE.md`.

**Fichiers de la stack, à reporter à la main** (hors du socle commun) : `tools\tester.ps1`, le contrôle
PSScriptAnalyzer (#145).

**Code de l'appli** : rien d'obligatoire. Une appli qui animait son propre fond hors de `FondAnime` écoute l'événement
`visibilite` (`ecouter`, `fenetreAffichee`) et retire tout contournement de la fenêtre réduite ; une appli qui charge
une bibliothèque qui écrit sur un prototype le vérifie sur l'exe (`freezePrototype`). Au besoin : `menu` de `Fenetre`,
page `pleine`, `Appli::garder_a_l_effacement` (et le README dit ce qui reste après « Supprimer aussi mes données »),
`Appli::fond_par_defaut`.

**Recette** : les nouvelles lignes de `docs/RECETTE.md` (fenêtre jamais vide, « interface montée » au journal).

## v2.5.0

Ce que la refonte d'Aria Vault a appris au socle : un client HTTPS partagé, un plantage qui se dit, des secrets qui
attendent l'identité, une reprise sur place, un démarrage avec Windows qui suit l'exe, le rangement de l'ancienne
version, les lignes de l'appli dans le menu de l'icône ; et la cartouche de famille autour du A (décision 0016). Rien
ne casse : une appli passe de la v2.4.x à la v2.5.0 par la PR « Monter le socle » et garde son comportement, sauf le
logo, qui se refait par `tools\icone.ps1` (voir « À reporter »).

### Ce qui change

| PR | Sujet |
| --- | --- |
| #123 | Cœur : `reprise::une_fois` reprend sur place, quand l'ancien dossier est le dossier de données lui-même. La copie laisse de côté `sauvegardes\`, `cache\` et `programme\`, et ne recopie jamais le dossier où elle s'écrit : avant, elle se recopiait sans fin. Contrat, « Reprise des données » |
| #124 | Cœur : une panique est notée au journal (genre « plantage », message et endroit), puis une boîte de Windows la dit avant l'arrêt de l'exe (`panic = "abort"`) : plus de fermeture sans un mot. Contrat, « Plantage » |
| #125 | Cœur : module `http` (fonction `http`, activée par `fenetre` et `telechargement`) : `http::client(delai)` et `http::configuration()`, HTTPS seul, par SChannel, avec les certificats et le proxy de Windows. `clippy.toml` refuse les clients `ureq` construits à la main (`disallowed-methods`) : le fournisseur TLS par défaut d'`ureq` paniquait au premier appel HTTPS |
| #126 | Interface : `outils.ouvrir(page)`, pour qu'une page en ouvre une autre (`pageExiste`, testé) |
| #127 | Cœur : `secrets` refuse de chiffrer tant que l'identité n'est pas définie (`identite::est_definie`) : un secret chiffré sous le nom d'essai ne se relisait plus. Contrat, « Secrets » |
| #128 | Recette (« Connexions sortantes » essayées en vrai) et CONTRIBUTING (« Dépanner l'exe ») |
| #129 | Stack : `tools\tester.ps1` lance `cargo check` sans les dépendances de test (une fonction manquante ne se cache plus derrière elles) ; `vite.config.ts` sort `aria-interface` du pré-empaquetage de Vite, qui plantait avec le paquet installé depuis l'archive |
| #130 | Cœur : la case « Démarrer avec Windows » n'est cochée que si l'entrée de `Run` lance l'exe en cours (`demarrage::lance`) ; l'exe installé reprend à son lancement une entrée qui lance un autre exe (`demarrage::windows::suivre`), comme celle de l'ancienne version d'une refonte. Contrat, « Démarrage avec Windows » |
| #131 | Recette : pour la première version sur le socle, la mise à jour de l'ancienne version accepte la release, et l'ancien exe ne démarre plus avec Windows |
| #132 | Cœur et interface : les lignes propres à l'appli dans le menu de l'icône (`Appli::menu_icone`, `EntreeMenu::agir`, `EntreeMenu::aller_a`, `Appli::sur_menu`, `icone::activer_entree` pour griser une ligne). `socle/LISEZ-MOI.md` dit aussi comment l'appli règle l'état de l'icône (`icone::changer`) |
| #133 | Logo : la cartouche de famille (décision 0016). `docs/logo.svg` devient le A commun, dans le socle commun ; `docs/symbole.svg` est le seul dessin de l'appli ; `tools\icone.ps1` assemble la cartouche, la mini-cartouche (icône Windows, menu latéral) et l'aperçu GitHub, puis les rend. `init.ps1 -Symbole` (`-ElementOrange` reste accepté) |
| #134 | Dépendances : `serde_json` 1.0.157 (RUSTSEC-2026-0649) |
| #135 | Squelette : une ligne de menu de l'icône et le motif du fond branchés en exemple ; recette : l'icône suit le métier, le fond est celui de la fiche |
| #136 | Cœur et interface : ranger ce que l'ancienne version a laissé (`ancienne_version`, `Appli::ancienne_version`), depuis un panneau des Paramètres, avec accord, dans `sauvegardes\ancienne-version-<date>\`, sans rien supprimer. Contrat, « Reprise des données » |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.5.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0016-cartouche-de-famille.md` ; `docs/logo.svg` (le A de la famille, qui remplace celui de l'appli) ;
modifiés `CONTRIBUTING.md`, `docs/CONTRAT.md`, `docs/RECETTE.md`, `docs/decisions/LISEZ-MOI.md` et
`tools/socle.txt`.

**Fichiers de la stack, à reporter à la main** (hors du socle commun) :
- `clippy.toml` : la liste `disallowed-methods` (#125) ;
- `tools\tester.ps1` : le contrôle `cargo check --workspace --locked` (#129) ;
- `interface\vite.config.ts` : `optimizeDeps: { exclude: ['aria-interface'] }` (#129) ;
- `tools\icone.ps1` : le nouveau script entier (#133).

**Logo** : dessiner le symbole de l'appli dans `docs/symbole.svg` (l'ancien élément orange peut servir de départ),
reprendre `docs/logo.svg` du modèle, lancer `.\tools\icone.ps1`, puis déposer `docs/apercu-github.png` dans les
réglages du dépôt (Social preview, à la main). La ligne de la fiche devient « Symbole de la cartouche ».

**Code de l'appli** :
- un client HTTP construit avec `ureq` passe par `aria_coeur::http::client` (clippy le refuse sinon) ;
- un outil en ligne de commande ou un test qui touche aux secrets appelle d'abord `identite::definir` ;
- une appli en arrière-plan règle l'état de son icône par `icone::changer` à chaque changement de son métier, et
  déclare ses lignes de menu par `Appli::menu_icone` si elle en a ;
- une appli issue d'une refonte déclare les restes de son ancienne version par `Appli::ancienne_version`.

**Recette** : les nouvelles lignes de `docs/RECETTE.md` (connexions sortantes, première version sur le socle, icône
de notification, fond de la fiche).

## v2.4.0

Le motif du fond animé fourni par l'appli et une mise à jour refusée quand l'appli est occupée (demandés par Aria
JDR), une page large et la limite des copies d'un fichier souvent réécrit (demandés par Aria MD), et la règle de
sobriété du contrat. Rien ne casse : une appli passe de la v2.3.x à la v2.4.0 par la PR « Monter le socle », et garde
son comportement tant qu'elle n'utilise pas ces nouveautés.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #112 | Interface : prop facultative `motif` de `Fenetre` (et de `FondAnime`), de type `MotifFond` : une fonction qui dessine un élément à un instant donné (contexte du canvas, position, taille, avancée de 0 à 1, couleur, ratio de l'écran, zone, et `HasardElement` : ligne, retard, angle de départ, sens, trois valeurs libres). Types `MotifFond`, `ElementFond` et `HasardElement` exportés. Les règles du fond restent dans `fond.ts`, qui gagne `tirerElement`, `placer` et `dessinerPassage`, testés. Un motif qui lève une erreur arrête le fond au lieu d'échouer à chaque image |
| #112 | Cœur : `Appli::empecher_mise_a_jour(occupee)`, où `occupee: impl Fn(&AppHandle) -> Option<String> + Send + Sync + 'static` rend la raison quand l'appli est occupée ; `installer_mise_a_jour` la demande avant le téléchargement et juste avant d'installer, et rend « mise à jour impossible pour l'instant : <raison> », que le dialogue affiche tel quel |
| #112 | Contrat (« Fond animé », « Mises à jour »), guide, recette et `socle/LISEZ-MOI.md` |
| #114 | Contrat : section « Sobriété » (rien ne travaille pour l'affichage fenêtre cachée, événements plutôt que boucle, écritures groupées, réglage de performance mesuré) ; décision 0015 ; recette, case « Fenêtre cachée » dans « Budget » |
| #115, #116 | Dépendances npm mineures du socle et du squelette |
| #117 | CI : codeql-action 4.39.5 et install-action 2.90.11, aussi dans `_socle/outils.txt` de la stack |
| #118 | Interface : une page peut se déclarer `large` dans sa famille et va jusqu'à 1760 px (`pageLarge`, testé ; le banc de rendu mesure la largeur des pages). Contrat, « Taille ». Demandé par Aria MD |
| #119 | Cœur : `fichiers::reecrire_en_gardant` et `sauvegardes::elaguer`, pour une appli qui ne garde que les copies les plus récentes d'un fichier qu'elle réécrit souvent. Sans ces appels, rien n'est supprimé. Contrat, « Fichiers et dossiers ». Demandé par Aria MD |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.4.0. Pas de changement de format
de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0015-sobriete.md` ; modifiés `docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`,
`docs/decisions/LISEZ-MOI.md` et `tools/socle.txt`.

**Fichiers à marqueurs, à reporter à la main** (Dependabot le propose aussi) : `taiki-e/install-action` en v2.90.11
dans `.github/workflows/tests.yml` et `release.yml`.

**Code de l'appli** : rien d'obligatoire. Une appli avec une page de travail large la déclare `large` dans sa famille ;
une appli qui réécrit souvent un même fichier peut passer de `fichiers::reecrire` à `reecrire_en_gardant`, et sa fiche
dit alors combien de copies elle garde. Une appli vérifie aussi qu'elle respecte « Sobriété ». Une appli dont la fiche décrit un motif le passe à `Fenetre` (`motif`), et
retire sa propre copie du fond animé si elle en avait une. Une appli qui ne doit pas se mettre à jour pendant un
travail en cours appelle `Appli::empecher_mise_a_jour` dans son `main.rs`, et le dit dans sa fiche.

**Recette** : la nouvelle ligne de la section « Mise à jour » de `docs/RECETTE.md`, pour une appli qui refuse la mise à
jour quand elle est occupée.

## v2.3.0

Les versions d'essai (`X.Y.Z-essai.N`), publiées en préversion : le socle lit leur version et leur propose la version
publiée qu'elles préparent, et la chaîne de release les accepte (décision 0014). La recette sait aussi mesurer le budget
de la fiche. Rien ne casse : une appli passe de la
v2.2.x à la v2.3.0 par la PR « Monter le socle », et n'a rien d'autre à faire si elle ne publie pas de version d'essai.
Cette version reprend aussi la v2.2.1 (fenêtre déplaçable par toute la bande du haut, mise en page tenue de 900 × 600),
qui n'a jamais été publiée à part : une appli en v2.2.0 reçoit les deux d'un coup.

### Ce qui change

| PR | Sujet |
| --- | --- |
| #103, #104 | Reprise de la v2.2.1 (voir sa section plus bas) : bande du haut qui déplace la fenêtre, mise en page de 900 × 600 au plein écran, banc de rendu `npm run rendu` |
| #108 | Socle : `mises_a_jour::{SUFFIXE_ESSAI, Actuelle, lire_actuelle}` ; `analyser` prend une `impl Into<Actuelle>` (un `Version` passe encore tel quel) ; `identite::est_essai()` ; la fenêtre cherche sa mise à jour par `lire_actuelle` : une version d'essai ne la cherchait jamais, faute de pouvoir lire sa propre version |
| #108 | Chaîne de release : `version.ps1` de la stack rust-tauri et `verifier-release.ps1` acceptent `X.Y.Z-essai.N` et le tag `vX.Y.Z-essai.N` ; `release.yml` crée la release d'une version d'essai en préversion (`--prerelease`) |
| #108 | `tools\tester.ps1` : tags d'essai acceptés ou refusés, `version.ps1` de la stack sur quatre versions ; décision 0014, contrat, recette, guide |
| #109 | Recette : nouvelle section « Budget », deux cases à cocher sur la prerelease. Mémoire au repos : l'appli sur l'Accueil, sans tâche ni action pendant deux minutes, processus WebView2 compris, relevée dans le Gestionnaire des tâches. Délai d'ouverture : du double clic sur l'exe à la fenêtre utilisable, sur trois lancements, le plus lent retenu. La taille de l'exe vient toujours de `BUILDINFO.txt` |

### À reporter dans les applis

**Socle** : la PR « Monter le socle » passe `aria-coeur` et `aria-interface` à la v2.3.0. `aria-interface` porte les
corrections de la v2.2.1 (bande du haut, mise en page). Pas de changement de format de `reglages.json`.

**Socle commun** (`.\tools\verifier-socle.ps1` les signale ; à recopier tels quels) : nouveau
`docs/decisions/0014-versions-d-essai.md` ; modifiés `docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`,
`docs/decisions/LISEZ-MOI.md`, `docs/releases/LISEZ-MOI.md`, `tools/verifier-release.ps1`, `tools/socle.txt`. Une appli
encore en v2.2.0 reprend aussi ceux de la v2.2.1 (`docs/CONTRAT.md`, `docs/GUIDE.md`, `docs/RECETTE.md`, voir plus bas).

**Fichiers à marqueurs, à reporter à la main** :

| Fichier | Ce qui change |
| --- | --- |
| `.github/workflows/release.yml` | étape « Release en brouillon » : `$options = @('--draft', '--verify-tag')`, plus `--prerelease` quand le tag finit par `-essai.N` |
| `tools/version.ps1` | copié de `stacks/rust-tauri/tools/version.ps1` : le motif de version devient `X.Y.Z` ou `X.Y.Z-essai.N` |

**Recette** : la section « Budget » de `docs/RECETTE.md` : les deux valeurs relevées se comparent à la ligne « Budget »
de la fiche de l'appli, et un budget dépassé se dit dans les notes de la version (`docs/CONTRAT.md`, Cap). Et la nouvelle
ligne de la section « Mise à jour », pour une appli qui publie des versions d'essai. Une appli encore en v2.2.0 fait aussi
la section « Fenêtre », et vérifie à 900 × 600 ses pages qui posent leurs propres cases ou rangées de boutons (règle
Taille du contrat).

**Gestes à la main** : aucun pour une appli qui ne publie pas de version d'essai. Une appli qui avait porté ces fonctions
chez elle (version d'essai, lecture de sa version, préversion) reprend les fichiers du socle commun tels quels, retire
ses copies de `Actuelle` et de `lire_actuelle` au profit de celles du socle, et garde dans sa fiche, comme écarts, ce que
le contrat écarte encore pour ses versions d'essai.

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

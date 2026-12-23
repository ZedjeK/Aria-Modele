// Les gestes du banc de rendu, joués après les mesures de verifier.mjs dans la plus petite fenêtre : ce qui se lit
// quand le cœur refuse une commande lancée depuis un dialogue, quand une réponse a changé depuis l'ouverture de la page,
// quand un contenu dépasse la fenêtre, quand une mise à jour se suit et s'annule, et quand deux éléments portent le même
// nom. Chaque essai change les réponses simulées (`window.banc`, posé par rendu.ts), fait le geste comme l'utilisateur,
// puis regarde l'écran ; sur chaque photo, les boutons d'un dialogue ouvert se voient en entier.
import { join } from 'node:path';

const FENETRE = { width: 900, height: 600 };
/** Le temps laissé à un bouton pour paraître ou se dégriser : au-delà, le geste est impossible. */
const PATIENCE = 3000;
/** Le temps laissé à l'écran pour suivre un geste. */
const REPOS = 250;

// Des refus tels que le cœur les écrit, chemins compris.
const DOSSIER = 'C:\\Users\\essai\\Desktop\\UnDossierAuNomVraimentTresLongSansAucunTiret\\.Aria-Essai';
const RESTAURATION_REFUSEE = `l'état actuel n'a pas pu être sauvegardé : sauvegarde vers ${DOSSIER}\\sauvegardes\\2026-11-29_18-07-09_1.json : Accès refusé. (os error 5)`;
const COMPARAISON_REFUSEE = "« 2026-11-29_07-30-12_1.json » n'est pas une sauvegarde";
const DEMARRAGE_REFUSE = "le démarrage avec Windows n'a pas pu être changé : Accès refusé. (os error 5)";
const REGLAGES_REFUSES = `réglages non enregistrés : écriture de ${DOSSIER}\\reglages.json : Espace insuffisant sur le disque. (os error 112)`;
const REPONSE_PERDUE = "la réponse n'est pas partie : réessaie";
const ANNULATION_REFUSEE = 'tâche introuvable : elle est peut-être finie';
const MISE_A_JOUR_ANNULEE = "mise à jour annulée ; rien n'a changé";

const ANCIENNE = 'socle_apercu_ancienne_version';
const EXE_ANCIEN = 'C:\\Users\\exemple\\AncienneEssai\\AncienneEssai.exe';

const repondre = (page, commande, valeur) => page.evaluate(([c, v]) => window.banc.repondre(c, v), [commande, valeur]);
const refuser = (page, commande, message) => page.evaluate(([c, m]) => window.banc.refuser(c, m), [commande, message]);
const emettre = (page, evenement, charge) => page.evaluate(([e, c]) => window.banc.emettre(e, c), [evenement, charge]);

/** L'ancienne version vue par le cœur : les exes qui tournent encore. */
const ancienneLancee = (page, enCours) =>
  page.evaluate(([c, exes]) => window.banc.repondre(c, { ...window.banc.lire(c), enCours: exes }), [ANCIENNE, enCours]);

/** Une commande du cœur qui dure : elle ne répond pas, jusqu'à ce que `window.arreter` la refuse. */
const fairePatienter = (page, commande) =>
  page.evaluate((c) => window.banc.repondre(c, new Promise((_, refuser) => (window.arreter = refuser))), commande);

/** Une demande d'action d'une autre appli, telle que le cœur l'annonce. */
const demander = (page, numero, description) =>
  emettre(page, 'echange-a-accepter', { numero, appelant: 'aria-essai', description, details: '{\n  "titre": "Essai"\n}' });

const bouton = (lieu, nom) => lieu.getByRole('button', { name: nom, exact: true }).first();
const dialogue = (page) => page.locator('dialog[open]');

async function cliquer(page, cible) {
  await cible.click();
  await page.waitForTimeout(REPOS);
}

/** L'erreur se lit dans le dialogue ouvert, dans une zone annoncée aux lecteurs d'écran, sans avoir à défiler. */
function erreurLue(page, attendue) {
  return page.evaluate((message) => {
    const ouvert = document.querySelector('dialog[open]');
    if (!ouvert) return ["dialogue fermé : l'erreur ne s'y lit pas"];
    const zone = [...ouvert.querySelectorAll('[role="status"], [role="alert"]')].find((e) => e.textContent.includes(message));
    if (!zone) return [`erreur absente du dialogue : « ${message.slice(0, 60)}… »`];
    const r = zone.getBoundingClientRect();
    if (r.top < 0 || r.bottom > innerHeight + 1) return [`erreur hors de vue : ${Math.round(r.top)}..${Math.round(r.bottom)} px sur ${innerHeight}`];
    return zone.scrollWidth > zone.clientWidth + 1 ? ['erreur plus large que sa zone'] : [];
  }, attendue);
}

/** Dans la page : les boutons du bas de chaque dialogue ouvert qui ne se voient pas en entier sans défiler. */
export function boutonsCaches() {
  return [...document.querySelectorAll('dialog[open] .cadre')].flatMap((cadre) => {
    const bord = cadre.getBoundingClientRect();
    const bas = Math.min(bord.bottom, innerHeight);
    return [...cadre.querySelectorAll('.dedans > .pied button')].flatMap((bouton) => {
      const r = bouton.getBoundingClientRect();
      if (r.top >= bord.top && r.bottom <= bas) return [];
      const place = `${Math.round(r.top)}..${Math.round(r.bottom)} px, cadre jusqu'à ${Math.round(bas)}`;
      return [`« ${bouton.textContent.trim()} » caché sous le bord du dialogue : ${place}`];
    });
  });
}

/** Le problème à dire si une condition n'est pas remplie, sinon rien. */
const si = (faux, probleme) => (faux ? [probleme] : []);

const ESSAIS = [
  {
    nom: 'restauration refusée',
    photo: 'restauration-refusee',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      await refuser(page, 'socle_restaurer_sauvegarde', RESTAURATION_REFUSEE);
      await cliquer(page, bouton(page, 'Restaurer'));
      const restaurer = bouton(dialogue(page), 'Restaurer');
      await cliquer(page, restaurer);
      await photographier();
      noter(await erreurLue(page, RESTAURATION_REFUSEE));
      await repondre(page, 'socle_restaurer_sauvegarde', `${DOSSIER}\\conversations\\1.json`);
      await cliquer(page, restaurer);
      noter(si((await dialogue(page).count()) > 0, 'un second essai réussi ne ferme pas le dialogue'));
    },
  },
  {
    nom: 'comparaison refusée',
    photo: 'comparaison-refusee',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      await refuser(page, 'socle_comparer_sauvegarde', COMPARAISON_REFUSEE);
      await cliquer(page, bouton(page, 'Restaurer'));
      await photographier();
      noter(await erreurLue(page, COMPARAISON_REFUSEE));
      noter(si((await dialogue(page).getByText("Comparaison avec l'état actuel…").count()) > 0, 'la comparaison est annoncée sans fin'));
      noter(si(!(await bouton(dialogue(page), 'Restaurer').isEnabled()), '« Restaurer » est grisé'));
    },
  },
  {
    nom: "comparaison d'une autre copie, arrivée trop tard",
    photo: 'comparaison-tardive',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      const normale = await page.evaluate(() => window.banc.lire('socle_comparer_sauvegarde'));
      await page.evaluate(() => {
        const tardive = { json: true, differences: [{ champ: 'copie-refermee', avant: '1', apres: '2' }] };
        window.banc.repondre('socle_comparer_sauvegarde', new Promise((ok) => setTimeout(ok, 900, tardive)));
      });
      await cliquer(page, bouton(page, 'Restaurer'));
      await cliquer(page, bouton(dialogue(page), 'Annuler'));
      await repondre(page, 'socle_comparer_sauvegarde', normale);
      await cliquer(page, page.getByRole('button', { name: 'Restaurer', exact: true }).nth(1));
      await page.waitForTimeout(900);
      await photographier();
      noter(si((await dialogue(page).getByText('copie-refermee').count()) > 0, 'le dialogue montre la comparaison de la copie refermée'));
    },
  },
  {
    nom: 'comparaison plus haute que la fenêtre',
    photo: 'comparaison-longue',
    async jouer({ page, noter, photographier }) {
      const differences = Array.from({ length: 40 }, (_, i) => ({ champ: `champ ${i + 1}`, avant: null, apres: `${i}` }));
      await repondre(page, 'socle_comparer_sauvegarde', { json: true, differences });
      await cliquer(page, bouton(page, 'Journal'));
      await cliquer(page, bouton(page, 'Restaurer'));
      await photographier();
      // Sans souris : le contenu se fait défiler jusqu'à sa dernière ligne, au-dessus des boutons.
      await page.keyboard.press('Tab');
      await page.keyboard.press('End');
      await page.waitForTimeout(REPOS);
      const ligne = await dialogue(page).locator('tbody tr').last().boundingBox();
      const annuler = await bouton(dialogue(page), 'Annuler').boundingBox();
      noter(si(!ligne || !annuler || ligne.y + ligne.height > annuler.y, 'au clavier, la fin de la comparaison ne se voit pas'));
      noter(await page.evaluate(boutonsCaches));
    },
  },
  {
    nom: '« Démarrer avec Windows » refusé dans l’assistant',
    photo: 'assistant-demarrage',
    async jouer({ page, noter, photographier }) {
      await ouvrirReglagesDeLAssistant(page);
      await refuser(page, 'socle_regler_demarrage_auto', DEMARRAGE_REFUSE);
      const demarrer = dialogue(page).getByLabel('Démarrer avec Windows');
      await cliquer(page, demarrer);
      await photographier();
      noter(await erreurLue(page, DEMARRAGE_REFUSE));
      noter(si(await demarrer.isChecked(), 'la case reste cochée alors que Windows a refusé'));
    },
  },
  {
    nom: '« Démarrer avec Windows » changé dans l’assistant rouvert',
    photo: 'assistant-demarrage-suivi',
    async jouer({ page, noter, photographier }) {
      await ouvrirReglagesDeLAssistant(page);
      await repondre(page, 'socle_regler_demarrage_auto', true);
      await cliquer(page, dialogue(page).getByLabel('Démarrer avec Windows'));
      await cliquer(page, bouton(dialogue(page), 'Passer'));
      await photographier();
      noter(si(!(await page.getByLabel('Démarrer avec Windows').isChecked()), 'la case des Paramètres garde la valeur d’avant'));
    },
  },
  {
    nom: 'un bouton qui se grise garde le focus',
    photo: 'focus-garde',
    async jouer({ page, noter, photographier }) {
      const demandes = () => page.evaluate(() => window.banc.appels('socle_chercher_mise_a_jour').length);
      const devant = () => page.evaluate(() => document.activeElement?.textContent.trim());
      const nom = 'Vérifier maintenant';
      await cliquer(page, bouton(page, 'Paramètres'));
      await fairePatienter(page, 'socle_chercher_mise_a_jour');
      const verifier = bouton(page, nom);
      const avant = await demandes();
      await verifier.focus();
      await page.keyboard.press('Enter');
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si(await verifier.isEnabled(), `« ${nom} » se clique deux fois`));
      noter(si((await devant()) !== nom, `focus perdu pendant la recherche : ${(await devant())?.slice(0, 30)}`));
      await page.keyboard.press('Enter');
      await page.waitForTimeout(REPOS);
      noter(si((await demandes()) !== avant + 1, `${(await demandes()) - avant} recherches pour deux appuis`));
      await page.evaluate(() => window.arreter('recherche impossible'));
      await page.waitForTimeout(REPOS);
      noter(si(!(await verifier.isEnabled()), `« ${nom} » reste grisé après la recherche`));
      noter(si((await devant()) !== nom, 'focus perdu à la fin de la recherche'));
      // Grisé avant d'avoir le focus, il ne le reçoit pas ; et il le rend dès qu'on le quitte.
      await fairePatienter(page, 'socle_chercher_mise_a_jour');
      await page.keyboard.press('Enter');
      await page.keyboard.press('Tab');
      await page.waitForTimeout(REPOS);
      await page.keyboard.press('Shift+Tab');
      noter(si((await devant()) === nom, 'un bouton grisé reçoit le focus'));
    },
  },
  {
    nom: 'réglages refusés dans l’assistant',
    photo: 'assistant-reglages',
    async jouer({ page, noter, photographier }) {
      await ouvrirReglagesDeLAssistant(page);
      await refuser(page, 'socle_enregistrer_reglages', REGLAGES_REFUSES);
      await cliquer(page, dialogue(page).getByLabel('Afficher le fond animé'));
      noter(await erreurLue(page, REGLAGES_REFUSES));
      await cliquer(page, bouton(dialogue(page), 'Suivant'));
      await cliquer(page, bouton(dialogue(page), 'Terminer'));
      await photographier();
      noter(await erreurLue(page, REGLAGES_REFUSES));
      // Un disque plein n'enferme personne : « Passer » ferme quand même.
      await cliquer(page, bouton(dialogue(page), 'Passer'));
      noter(si((await dialogue(page).count()) > 0, '« Passer » ne ferme pas'));
    },
  },
  {
    nom: 'mise à jour suivie, annulée, puis relancée',
    photo: 'mise-a-jour',
    async jouer({ page, noter, photographier }) {
      const tache = async (id, libelle, etape, progression, detail) => {
        await emettre(page, 'tache', { id, libelle, detail, progression, etape });
        await page.waitForTimeout(REPOS);
      };
      // Le libellé que donne le cœur (`libelle`, fenetre/mise_a_jour.rs).
      const suivre = (id, ...reste) => tache(id, 'Mise à jour 0.2.0', ...reste);
      const installer = bouton(dialogue(page), 'Installer la mise à jour');
      const annuler = bouton(dialogue(page), 'Annuler');
      const barres = dialogue(page).getByRole('progressbar');

      await cliquer(page, bouton(page, 'Voir'));
      await fairePatienter(page, 'socle_installer_mise_a_jour');
      await cliquer(page, installer);
      await tache(1, "Analyse de l'appli", 'en-cours', 0.9, '');
      await suivre(2, 'en-cours', 0.42, 'téléchargement');
      await photographier();
      noter(si((await barres.count()) !== 1, `${await barres.count()} barres dans le dialogue au lieu d'une`));
      noter(si((await barres.first().getAttribute('aria-valuenow')) !== '42', 'la progression ne se lit pas'));
      noter(si(await installer.isEnabled(), '« Installer la mise à jour » se clique deux fois'));
      const cadre = await annuler.boundingBox();
      noter(si(!cadre || cadre.y + cadre.height > FENETRE.height, '« Annuler » est hors de vue'));

      await cliquer(page, annuler);
      await suivre(2, 'annulee', null, 'annulée');
      await page.evaluate((message) => window.arreter(message), MISE_A_JOUR_ANNULEE);
      await page.waitForTimeout(REPOS);
      noter(await erreurLue(page, MISE_A_JOUR_ANNULEE));
      noter(si((await dialogue(page).locator('.erreur').count()) > 0, 'une annulation voulue se lit comme une erreur'));
      noter(si((await barres.count()) > 0, 'la barre reste après une annulation'));
      noter(si(!(await bouton(dialogue(page), 'Plus tard').isEnabled()), '« Plus tard » reste grisé après une annulation'));

      await fairePatienter(page, 'socle_installer_mise_a_jour');
      await cliquer(page, installer);
      await suivre(3, 'en-cours', 0.07, 'téléchargement');
      noter(si(!(await annuler.isEnabled()), '« Annuler » reste grisé au second essai'));
      await suivre(3, 'finie', 1, 'téléchargée et vérifiée');
      noter(si((await annuler.count()) > 0, '« Annuler » reste proposé pendant le remplacement des fichiers'));
      noter(si((await dialogue(page).getByText('Installation, puis relance').count()) === 0, "l'installation ne se dit pas"));
      await page.evaluate(() => window.arreter("« Aria-Essai.exe » n'a pas pu être remplacé : Accès refusé."));
      await page.waitForTimeout(REPOS);
      noter(si((await dialogue(page).locator('.erreur').count()) !== 1, 'un échec ne se lit pas comme une erreur'));
    },
  },
  {
    nom: 'ancienne version fermée entre deux ouvertures',
    photo: 'ancienne-reouverte',
    async jouer({ page, noter, photographier }) {
      await ancienneLancee(page, [EXE_ANCIEN]);
      await cliquer(page, bouton(page, 'Paramètres'));
      await cliquer(page, bouton(page, "Ranger l'ancienne version"));
      const ranger = bouton(dialogue(page), 'Ranger');
      noter(si(await ranger.isEnabled(), '« Ranger » est proposé alors que l’ancienne version tourne'));
      await cliquer(page, bouton(dialogue(page), 'Annuler'));
      await ancienneLancee(page, []);
      await cliquer(page, bouton(page, "Ranger l'ancienne version"));
      await photographier();
      noter(si(!(await ranger.isEnabled()), '« Ranger » reste grisé, ancienne version fermée'));
    },
  },
  {
    nom: 'ancienne version fermée, dialogue ouvert',
    photo: 'ancienne-verifiee',
    async jouer({ page, noter, photographier }) {
      // Deux processus du même exe : le cœur donne une ligne par processus.
      await ancienneLancee(page, [EXE_ANCIEN, EXE_ANCIEN]);
      await cliquer(page, bouton(page, 'Paramètres'));
      await cliquer(page, bouton(page, "Ranger l'ancienne version"));
      await photographier();
      noter(si((await dialogue(page).getByText(EXE_ANCIEN).count()) !== 1, "l'exe qui tourne n'est pas dit une seule fois"));
      await ancienneLancee(page, []);
      await cliquer(page, bouton(dialogue(page), 'Vérifier de nouveau'));
      noter(si(!(await bouton(dialogue(page), 'Ranger').isEnabled()), '« Vérifier de nouveau » laisse « Ranger » grisé'));
    },
  },
  {
    nom: 'accord donné à une autre appli, réponse perdue',
    photo: 'echange-perdu',
    async jouer({ page, noter, photographier }) {
      await demander(page, 1, 'Ajouter une note');
      await demander(page, 2, 'Effacer une note');
      await refuser(page, 'socle_repondre_echange', REPONSE_PERDUE);
      await cliquer(page, bouton(dialogue(page), 'Accepter'));
      await photographier();
      noter(await erreurLue(page, REPONSE_PERDUE));
      noter(si((await dialogue(page).getByText('Ajouter une note').count()) === 0, 'la demande a disparu sans que la réponse soit partie'));
      await repondre(page, 'socle_repondre_echange', null);
      await cliquer(page, bouton(dialogue(page), 'Accepter'));
      noter(si((await dialogue(page).getByText('Effacer une note').count()) === 0, 'la demande suivante ne se montre pas'));
      noter(si((await dialogue(page).getByText(REPONSE_PERDUE).count()) > 0, "l'erreur d'une demande se lit sous la suivante"));
    },
  },
  {
    nom: 'une réponse par demande',
    photo: 'demande-suivante',
    async jouer({ page, noter, photographier }) {
      const reponses = () => page.evaluate(() => window.banc.appels('socle_repondre_echange').map((a) => a.numero));
      const attendre = async (attendues, probleme) => {
        const recues = await reponses();
        noter(si(recues.join() !== attendues.join(), `${probleme} : réponses aux demandes ${recues.join(', ') || 'aucune'}`));
      };
      await demander(page, 1, 'Ajouter une note');
      await demander(page, 2, 'Effacer une note');
      await demander(page, 3, 'Renommer une note');
      const accepter = bouton(dialogue(page), 'Accepter');
      await accepter.click({ trial: true });
      const cadre = await accepter.boundingBox();
      const [x, y] = [cadre.x + cadre.width / 2, cadre.y + cadre.height / 2];
      await page.mouse.dblclick(x, y);
      await page.waitForTimeout(REPOS);
      await photographier();
      await attendre([1], 'double clic');
      await page.mouse.click(x, y);
      await page.waitForTimeout(REPOS);
      await attendre([1], 'clic à l’ouverture de la suivante');
      // Au clavier, touche gardée enfoncée : elle répond à la demande affichée, et à elle seule.
      await accepter.click({ trial: true });
      await accepter.focus();
      for (let i = 0; i < 5; i += 1) {
        await page.keyboard.down('Enter');
        await page.waitForTimeout(REPOS);
      }
      await page.keyboard.up('Enter');
      await attendre([1, 2], 'touche gardée enfoncée');
      noter(si((await dialogue(page).getByText('Renommer une note').count()) !== 1, 'la dernière demande ne se montre plus'));
    },
  },
  {
    nom: 'Échap, deux dialogues ouverts',
    photo: 'deux-dialogues',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      await cliquer(page, bouton(page, 'Restaurer'));
      await demander(page, 1, 'Ajouter une note');
      await bouton(dialogue(page), 'Refuser').click({ trial: true });
      await photographier();
      const devant = page.getByRole('dialog', { name: 'Une autre appli demande une action', exact: true });
      noter(si((await devant.count()) !== 1, "le dialogue de devant ne s'annonce pas par son titre"));
      // Touche gardée enfoncée : le clavier la répète.
      await page.keyboard.down('Escape');
      await page.waitForTimeout(REPOS);
      await page.keyboard.down('Escape');
      await page.keyboard.up('Escape');
      await page.waitForTimeout(REPOS);
      noter(si((await dialogue(page).getByText('Ajouter une note').count()) > 0, 'Échap ne ferme pas le dialogue de devant'));
      noter(si((await dialogue(page).getByText('Ce qui sera remis').count()) === 0, 'Échap ferme aussi le dialogue de derrière'));
    },
  },
  {
    nom: 'deux pastilles et deux familles du même nom',
    photo: 'doublons',
    suffixe: '?doublons',
    async jouer({ page, noter, photographier }) {
      await photographier();
      noter(si((await page.locator('.etat-direct li', { hasText: 'Moteur' }).count()) !== 2, 'les deux pastilles « Moteur » ne se montrent pas'));
      noter(si((await page.locator('.famille', { hasText: 'Appli' }).count()) !== 2, 'les deux familles « Appli » ne se montrent pas'));
    },
  },
  {
    nom: 'deux tâches du même libellé',
    photo: 'taches-jumelles',
    async jouer({ page, noter, photographier }) {
      const tache = (id, progression) => ({ id, libelle: 'Téléchargement', detail: '', progression, etape: 'en-cours' });
      await emettre(page, 'tache', tache(1, 0.24));
      await emettre(page, 'tache', tache(2, 0.71));
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si((await page.locator('.etat-direct li', { hasText: 'Téléchargement' }).count()) !== 2, 'les deux tâches ne se montrent pas'));
    },
  },
  {
    nom: 'annulation d’une tâche refusée',
    photo: 'annulation-refusee',
    async jouer({ page, noter, photographier }) {
      await emettre(page, 'tache', { id: 1, libelle: 'Analyse', detail: 'fichier 3', progression: 0.24, etape: 'en-cours' });
      await refuser(page, 'socle_annuler_tache', ANNULATION_REFUSEE);
      const annuler = bouton(page.locator('.tache'), 'Annuler');
      await cliquer(page, annuler);
      await photographier();
      noter(si((await page.getByText(ANNULATION_REFUSEE).count()) === 0, "l'erreur ne se lit pas"));
      noter(si(!(await annuler.isEnabled()), '« Annuler » reste grisé après un refus'));
      noter(si((await page.getByText('Annulation demandée…').count()) > 0, "l'annulation refusée est annoncée comme demandée"));
    },
  },
  {
    nom: 'sauvegarde reconnue à son titre',
    photo: 'sauvegarde-titree',
    async jouer({ page, noter, photographier }) {
      const titre = await page.evaluate(() => window.banc.lire('socle_lister_sauvegardes')[0].titre);
      await cliquer(page, bouton(page, 'Journal'));
      noter(si((await page.locator('tbody tr', { hasText: titre }).count()) !== 1, 'le titre ne se lit pas dans la liste'));
      await cliquer(page, bouton(page, 'Restaurer'));
      await photographier();
      noter(si((await dialogue(page).getByText(titre).count()) !== 1, 'le titre ne se lit pas dans le dialogue'));
    },
  },
  {
    nom: 'deux champs qui se lisent pareil dans une comparaison',
    photo: 'champs-jumeaux',
    async jouer({ page, noter, photographier }) {
      // Le cœur sépare les clés par un point : {"a.b":1} et {"a":{"b":1}} donnent le même champ.
      const difference = { champ: 'a.b', avant: null, apres: '1' };
      await repondre(page, 'socle_comparer_sauvegarde', { json: true, differences: [difference, difference] });
      await cliquer(page, bouton(page, 'Journal'));
      await cliquer(page, bouton(page, 'Restaurer'));
      await photographier();
      noter(si((await dialogue(page).locator('tbody tr').count()) !== 2, 'les deux différences ne se montrent pas'));
    },
  },
];

/** L'assistant rouvert depuis les Paramètres, sur l'étape des réglages. */
async function ouvrirReglagesDeLAssistant(page) {
  await cliquer(page, bouton(page, 'Paramètres'));
  await cliquer(page, bouton(page, "Revoir l'assistant"));
  await cliquer(page, bouton(dialogue(page), 'Suivant'));
}

/** Joue chaque essai dans une page neuve, écrit une ligne par résultat, et rend le nombre de problèmes. */
export async function essayerGestes(ouvrirPage, adresse, captures) {
  let echecs = 0;
  for (const { nom, photo, suffixe = '', jouer } of ESSAIS) {
    const page = await ouvrirPage({ viewport: FENETRE });
    page.setDefaultTimeout(PATIENCE);
    const problemes = [];
    page.on('pageerror', (e) => problemes.push(e.message));
    const noter = (trouves) => problemes.push(...trouves);
    const photographier = async () => {
      await page.screenshot({ path: join(captures, `geste-${photo}.png`) });
      noter(await page.evaluate(boutonsCaches));
    };
    try {
      await page.goto(adresse + suffixe);
      await page.waitForSelector('.barre');
      await page.waitForTimeout(REPOS);
      await jouer({ page, noter, photographier });
    } catch (e) {
      problemes.push(`geste impossible : ${e.message.split('\n')[0]}`);
      await photographier();
    }
    await page.close();
    if (problemes.length === 0) console.log(`  OK     geste, ${nom}`);
    else {
      echecs += problemes.length;
      for (const p of problemes) console.log(`  ÉCHEC  geste, ${nom} : ${p}`);
    }
  }
  return echecs;
}

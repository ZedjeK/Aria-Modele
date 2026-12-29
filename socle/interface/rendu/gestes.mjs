// Les gestes du banc de rendu, joués après les mesures de verifier.mjs dans la plus petite fenêtre : ce qui se lit
// quand le cœur refuse une commande lancée depuis un dialogue, quand une réponse a changé depuis l'ouverture de la page,
// quand un contenu dépasse la fenêtre, quand une mise à jour se suit et s'annule, quand une opération couvre l'appli, et
// quand deux éléments portent le même nom. Chaque essai change les réponses simulées (`window.banc`, posé par rendu.ts),
// fait le geste comme l'utilisateur, puis regarde l'écran ; sur chaque photo, les boutons d'un dialogue ou de l'écran
// « en cours » se voient en entier.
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
const RANGEMENTS = 'socle_rangements_ancienne_version';
const EFFACER = 'socle_effacer_ancienne_version';
const EFFACEMENT_REFUSE = "rien n'a été effacé, un de ses fichiers est sans doute ouvert ailleurs : Accès refusé. (os error 5)";
const RANGEMENT = 'ancienne-version-1766800000';
const EFFACEMENT_INCOMPLET = `effacement incomplet, il en reste dans ${DOSSIER}\\sauvegardes\\${RANGEMENT}.effacement : Accès refusé. (os error 5)`;
const EXE_ANCIEN = 'C:\\Users\\exemple\\AncienneEssai\\AncienneEssai.exe';

const repondre = (page, commande, valeur) => page.evaluate(([c, v]) => window.banc.repondre(c, v), [commande, valeur]);
const refuser = (page, commande, message) => page.evaluate(([c, m]) => window.banc.refuser(c, m), [commande, message]);
const emettre = (page, evenement, charge) => page.evaluate(([e, c]) => window.banc.emettre(e, c), [evenement, charge]);

/** L'ancienne version vue par le cœur : les exes qui tournent encore. */
const ancienneLancee = (page, enCours) =>
  page.evaluate(([c, exes]) => window.banc.repondre(c, { ...window.banc.lire(c), enCours: exes }), [ANCIENNE, enCours]);

/** Le rangement encore sur le disque, tel que le cœur le relit : les exes qui tournent depuis lui, et ce qui a changé. */
const rangementRelu = (page, enCours, champs = {}) =>
  page.evaluate(
    ([c, change]) => window.banc.repondre(c, window.banc.lire(c).map((r) => ({ ...r, ...change }))),
    [RANGEMENTS, { ...champs, enCours }],
  );

/** Les rangements dont l'effacement a été demandé au cœur, par leur nom. */
const effacements = (page) => page.evaluate((c) => window.banc.appels(c).map((a) => a.nom), EFFACER);

/** Une commande du cœur qui dure : elle ne répond pas, jusqu'à ce que `window.arreter` la refuse. */
const fairePatienter = (page, commande) =>
  page.evaluate((c) => window.banc.repondre(c, new Promise((_, refuser) => (window.arreter = refuser))), commande);

/** Une demande d'action d'une autre appli, telle que le cœur l'annonce. */
const demander = (page, numero, description) =>
  emettre(page, 'echange-a-accepter', { numero, appelant: 'aria-essai', description, details: '{\n  "titre": "Essai"\n}' });

/** Une tâche telle que le cœur l'annonce, en cours depuis cinq secondes. */
export const tacheDuCoeur = (id, champs = {}) => ({
  id,
  libelle: 'Téléchargement',
  detail: '',
  progression: null,
  etape: 'en-cours',
  debut: Date.now() - 5000,
  annulable: true,
  lectureSeule: false,
  enGrand: false,
  ...champs,
});

const bouton = (lieu, nom) => lieu.getByRole('button', { name: nom, exact: true }).first();
const dialogue = (page) => page.locator('dialog[open]');
const carte = (page) => page.locator('.ecran .carte');

/** Dans la page : ce que l'écran « en cours » laisse passer. Il couvre tout, sauf la barre de titre. */
function couverture() {
  const problemes = [];
  const viser = (element) => {
    const r = element.getBoundingClientRect();
    return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  };
  for (const cible of document.querySelectorAll('.menu button, .page button, .bandeau button')) {
    if (cible.contains(viser(cible))) problemes.push(`« ${cible.textContent.trim()} » se clique encore sous l'écran`);
    cible.focus();
    if (document.activeElement === cible) problemes.push(`« ${cible.textContent.trim()} » prend encore le focus`);
  }
  for (const cible of document.querySelectorAll('.barre .boutons button')) {
    if (!cible.contains(viser(cible))) problemes.push(`« ${cible.title} » ne se clique plus : l'écran le couvre`);
  }
  const place = document.querySelector('.ecran .carte').getBoundingClientRect();
  if (place.top < 44 || place.bottom > innerHeight || place.left < 0 || place.right > innerWidth) problemes.push('la carte sort de la fenêtre');
  for (const e of document.querySelectorAll('.ecran .carte *')) {
    if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).textOverflow !== 'ellipsis' && e.clientWidth > 0)
      problemes.push(`${e.tagName.toLowerCase()} de la carte déborde sur le côté`);
    if (e.getBoundingClientRect().right > place.right + 1) problemes.push(`${e.tagName.toLowerCase()} sort de la carte par la droite`);
  }
  return problemes;
}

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
  return [...document.querySelectorAll('dialog[open] .cadre, .ecran .carte')].flatMap((cadre) => {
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
    nom: 'dossier des données ouvert depuis les Paramètres',
    photo: 'ouvrir-donnees',
    async jouer({ page, noter, photographier }) {
      const refus = "le dossier des données n'a pas pu être ouvert : Accès refusé. (os error 5)";
      const etat = page.locator('.page > .etat');
      await cliquer(page, bouton(page, 'Paramètres'));
      const ouvrir = bouton(page, 'Ouvrir le dossier des données');
      await cliquer(page, ouvrir);
      await photographier();
      const appels = await page.evaluate(() => window.banc.appels('socle_ouvrir_donnees'));
      noter(si(appels.length !== 1, `${appels.length} demande(s) au cœur pour un clic`));
      noter(si(Object.keys(appels[0] ?? {}).length > 0, "l'interface donne un chemin au cœur"));
      noter(si((await page.locator('.page').getByText(DOSSIER, { exact: true }).count()) !== 1, 'le chemin des données ne se lit pas'));
      await refuser(page, 'socle_ouvrir_donnees', refus);
      await cliquer(page, ouvrir);
      noter(si((await etat.innerText()) !== refus, "un refus ne se dit pas sur la ligne d'état"));
      await repondre(page, 'socle_ouvrir_donnees', null);
      await cliquer(page, ouvrir);
      noter(si((await etat.innerText()) !== '', "l'erreur d'avant reste après une ouverture réussie"));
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
    nom: 'champ de nombre et son texte d’aide',
    photo: 'champ-de-nombre',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Atelier'));
      await photographier();
      const champs = await page.evaluate(() =>
        [...document.querySelectorAll('.page input[type="number"]')].map((champ) => {
          const dessin = getComputedStyle(champ);
          const regle = document.createElement('canvas').getContext('2d');
          regle.font = dessin.font;
          return {
            largeur: champ.getBoundingClientRect().width,
            place: champ.clientWidth - parseFloat(dessin.paddingLeft) - parseFloat(dessin.paddingRight),
            aide: regle.measureText(champ.placeholder).width,
            parent: champ.parentElement.getBoundingClientRect().width,
          };
        }),
      );
      const [court, enLigne, enColonne] = champs;
      noter(si(court.largeur > 80, `un champ sans aide fait ${Math.round(court.largeur)} px`));
      for (const [ou, champ] of [['en ligne', enLigne], ['en colonne', enColonne]]) {
        noter(si(champ.place < champ.aide, `aide coupée ${ou} : ${Math.round(champ.aide)} px dans ${Math.round(champ.place)}`));
      }
      noter(si(enColonne.largeur < enColonne.parent - 1, "en colonne, le champ ne suit pas la largeur du formulaire"));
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
        await emettre(page, 'tache', tacheDuCoeur(id, { libelle, detail, progression, etape }));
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
    nom: "ancienne version effacée, après un refus",
    photo: 'ancienne-effacer',
    async jouer({ page, noter, photographier }) {
      await rangementRelu(page, [EXE_ANCIEN, EXE_ANCIEN]);
      await cliquer(page, bouton(page, 'Paramètres'));
      await cliquer(page, bouton(page, "Effacer l'ancienne version"));
      const effacer = bouton(dialogue(page), 'Effacer définitivement');
      noter(si(await effacer.isEnabled(), "l'effacement est proposé alors que l'ancienne version tourne"));
      await rangementRelu(page, []);
      await cliquer(page, bouton(dialogue(page), 'Vérifier de nouveau'));
      await photographier();
      noter(si((await dialogue(page).getByText("C'est définitif").count()) !== 1, 'le dialogue ne dit pas que c’est définitif'));
      // Le dialogue s'ouvre sans bouton choisi : Entrée n'efface rien.
      await cliquer(page, bouton(dialogue(page), 'Annuler'));
      await cliquer(page, bouton(page, "Effacer l'ancienne version"));
      await page.keyboard.press('Enter');
      await page.waitForTimeout(REPOS);
      noter(si((await effacements(page)).length > 0, "l'effacement part sans accord"));
      await refuser(page, EFFACER, EFFACEMENT_REFUSE);
      await cliquer(page, effacer);
      noter(await erreurLue(page, EFFACEMENT_REFUSE));
      await repondre(page, EFFACER, 498_073_600);
      await repondre(page, RANGEMENTS, []);
      await cliquer(page, effacer);
      noter(si((await dialogue(page).getByText('475 Mo rendus').count()) !== 1, 'la place rendue ne se dit pas'));
      noter(si((await effacements(page)).some((nom) => nom !== RANGEMENT), "un autre dossier que celui montré part"));
      await cliquer(page, bouton(dialogue(page), 'Fermer'));
      noter(si((await bouton(page, "Effacer l'ancienne version").count()) > 0, 'le bouton reste après l’effacement'));
    },
  },
  {
    nom: 'effacement arrêté en route, repris dans le même dialogue',
    photo: 'ancienne-effacer-reprise',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Paramètres'));
      await cliquer(page, bouton(page, "Effacer l'ancienne version"));
      const effacer = bouton(dialogue(page), 'Effacer définitivement');
      // Une partie est partie, puis Windows a refusé un exe que le cœur n'avait pas vu tourner : le dossier a changé de nom.
      await rangementRelu(page, [EXE_ANCIEN], { nom: `${RANGEMENT}.effacement`, taille: 2048 });
      await refuser(page, EFFACER, EFFACEMENT_INCOMPLET);
      await cliquer(page, effacer);
      noter(await erreurLue(page, EFFACEMENT_INCOMPLET));
      noter(si((await dialogue(page).getByText('Ce qui sera effacé (2 Ko)').count()) !== 1, 'le dialogue ne montre pas ce qui reste'));
      noter(si(await effacer.isEnabled(), "l'effacement est proposé alors que l'ancienne version tourne"));
      await photographier();
      await rangementRelu(page, []);
      await repondre(page, EFFACER, 2048);
      await cliquer(page, bouton(dialogue(page), 'Vérifier de nouveau'));
      await cliquer(page, effacer);
      noter(si((await dialogue(page).getByText('2 Ko rendus').count()) !== 1, "l'effacement ne se reprend pas"));
      const demandes = (await effacements(page)).join(', ');
      noter(si(demandes !== `${RANGEMENT}, ${RANGEMENT}.effacement`, `le reste n'est pas suivi sous son nouveau nom : ${demandes}`));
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
      await emettre(page, 'tache', tacheDuCoeur(1, { progression: 0.24 }));
      await emettre(page, 'tache', tacheDuCoeur(2, { progression: 0.71 }));
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si((await page.locator('.etat-direct li', { hasText: 'Téléchargement' }).count()) !== 2, 'les deux tâches ne se montrent pas'));
    },
  },
  {
    nom: 'annulation d’une tâche refusée',
    photo: 'annulation-refusee',
    async jouer({ page, noter, photographier }) {
      await emettre(page, 'tache', tacheDuCoeur(1, { libelle: 'Analyse', detail: 'fichier 3', progression: 0.24 }));
      await refuser(page, 'socle_annuler_tache', ANNULATION_REFUSEE);
      const annuler = bouton(page.locator('.tache'), 'Annuler');
      await cliquer(page, annuler);
      await photographier();
      noter(si((await page.getByText(ANNULATION_REFUSEE).count()) === 0, "l'erreur ne se lit pas"));
      noter(si(!(await annuler.isEnabled()), '« Annuler » reste grisé après un refus'));
      noter(si((await page.getByText('Annulation demandée…').count()) > 0, "l'annulation refusée est annoncée comme demandée"));
      await repondre(page, 'socle_annuler_tache', false);
      await cliquer(page, annuler);
      noter(si((await page.getByText('Annulation demandée…').count()) > 0, "l'annulation arrivée trop tard reste annoncée comme demandée"));
    },
  },
  {
    nom: 'tâche qui ne sait pas s’arrêter',
    photo: 'tache-sans-annulation',
    async jouer({ page, noter, photographier }) {
      await emettre(page, 'tache', tacheDuCoeur(1, { libelle: 'Restauration', annulable: false }));
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si((await page.locator('.tache').count()) !== 1, 'la tâche ne se montre pas'));
      noter(si((await bouton(page.locator('.tache'), 'Annuler').count()) > 0, '« Annuler » se propose alors que rien ne s’arrête'));
    },
  },
  {
    nom: 'dialogue fermé : le focus revient une image plus tard',
    photo: 'focus-rendu',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      const depart = bouton(page.locator('.page'), 'Restaurer');
      const aLeFocus = () => depart.evaluate((e) => document.activeElement === e);
      const contour = () => depart.evaluate((e) => e.matches(':focus-visible'));
      // Rendu dans le même geste que la fermeture, il n'est pas annoncé aux lecteurs d'écran.
      await page.evaluate(() => {
        new MutationObserver((_, veille) => {
          if (document.querySelector('dialog')) window.ouvert = true;
          else if (window.ouvert) {
            veille.disconnect();
            window.aussitot = document.activeElement?.textContent.trim().slice(0, 30);
            window.nullePart = document.activeElement === document.body;
          }
        }).observe(document.body, { childList: true, subtree: true });
      });
      await depart.focus();
      await page.keyboard.press('Enter');
      await dialogue(page).waitFor();
      await page.keyboard.press('Escape');
      await page.waitForTimeout(REPOS);
      await photographier();
      const [nullePart, aussitot] = await page.evaluate(() => [window.nullePart, window.aussitot]);
      noter(si(nullePart !== true, `le focus revient trop tôt : « ${aussitot} »`));
      noter(si(!(await aLeFocus()), 'le focus ne revient pas au bouton de départ'));
      noter(si(!(await contour()), 'au clavier, le bouton de départ reprend le focus sans contour'));
      // Sous le Narrateur, le relâchement d'Échap se perd parfois : l'appui suivant arrive marqué « répété ».
      for (const tour of [1, 2]) {
        await page.keyboard.press('Enter');
        await dialogue(page).waitFor();
        await page.keyboard.down('Escape');
        await page.waitForTimeout(REPOS);
        noter(si((await dialogue(page).count()) > 0, `Échap jamais relâché, tour ${tour} : le dialogue rouvert ne se ferme plus`));
      }
      await page.keyboard.up('Escape');
      await cliquer(page, depart);
      await cliquer(page, bouton(dialogue(page), 'Annuler'));
      noter(si(!(await aLeFocus()), 'à la souris, le focus ne revient pas au bouton de départ'));
      noter(si(await contour(), 'à la souris, le bouton de départ prend un contour de focus'));
    },
  },
  {
    nom: 'écran « en cours », puis arrière-plan',
    photo: 'en-cours',
    async jouer({ page, noter, photographier }) {
      const analyse = tacheDuCoeur(1, {
        libelle: "Analyse de l'espace disque",
        detail: `${DOSSIER}\\conversations\\un dossier au nom assez long pour être coupé`,
        progression: 0.42,
        lectureSeule: true,
        enGrand: true,
      });
      const depart = bouton(page.locator('.page'), 'Mesurer le disque');
      await depart.focus();
      await emettre(page, 'tache', analyse);
      await carte(page).waitFor();
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si(!(await carte(page).evaluate((e) => document.activeElement === e)), "la carte n'a pas le focus"));
      noter(si((await carte(page).getByText('Lecture seule').count()) !== 1, "la carte ne dit pas que rien n'est modifié"));
      noter(si((await carte(page).getByText(/^· depuis \d+ s$/).count()) !== 1, 'la durée ne se lit pas à côté du détail'));
      noter(await page.evaluate(couverture));
      // Un raccourci de l'appli, posé sur la fenêtre, n'agit pas sur une page qu'on ne voit plus.
      await page.evaluate(() => window.addEventListener('keydown', (e) => (window.touches = (window.touches ?? '') + e.key)));
      await page.keyboard.press('Delete');
      const recues = await page.evaluate(() => window.touches);
      noter(si(recues !== undefined, `la page couverte reçoit encore le clavier : ${recues}`));
      await page.keyboard.press('Escape');
      await page.waitForTimeout(REPOS);
      noter(si((await carte(page).count()) > 0, "Échap ne rend pas l'appli"));
      noter(si(!(await depart.evaluate((e) => document.activeElement === e)), "le focus ne revient pas au bouton qui l'avait"));
      noter(si((await page.evaluate(() => window.banc.appels('socle_annuler_tache').length)) > 0, "Échap arrête l'opération"));
      await emettre(page, 'tache', { ...analyse, progression: 0.6 });
      await page.waitForTimeout(REPOS);
      noter(si((await carte(page).count()) > 0, "l'opération laissée en arrière-plan revient couvrir l'appli"));
      noter(si((await page.locator('.etat-direct li', { hasText: 'Analyse' }).count()) !== 1, 'sa pastille ne se montre plus'));
    },
  },
  {
    nom: 'écran « en cours » : annulation demandée, refusée, puis faite',
    photo: 'en-cours-annulation',
    async jouer({ page, noter, photographier }) {
      const nettoyage = tacheDuCoeur(1, { libelle: 'Nettoyage', detail: 'fichiers temporaires', enGrand: true });
      await emettre(page, 'tache', nettoyage);
      await refuser(page, 'socle_annuler_tache', ANNULATION_REFUSEE);
      const annuler = bouton(carte(page), 'Annuler');
      await cliquer(page, annuler);
      await photographier();
      noter(si((await carte(page).getByRole('alert').getByText(ANNULATION_REFUSEE).count()) !== 1, 'le refus ne se lit pas dans la carte'));
      noter(si(!(await annuler.isEnabled()), '« Annuler » reste grisé après un refus'));
      await repondre(page, 'socle_annuler_tache', false);
      await cliquer(page, annuler);
      noter(si((await carte(page).getByText('Annulation demandée…').count()) > 0, 'une demande arrivée trop tard reste annoncée'));
      await repondre(page, 'socle_annuler_tache', true);
      await cliquer(page, annuler);
      noter(si((await carte(page).getByText('Annulation demandée…').count()) !== 1, "l'annulation demandée ne se dit pas"));
      noter(si((await carte(page).getByRole('alert').count()) > 0, "l'ancien refus reste affiché"));
      await emettre(page, 'tache', { ...nettoyage, etape: 'annulee' });
      await page.waitForTimeout(REPOS);
      noter(si((await carte(page).count()) > 0, "annulée, l'opération couvre encore l'appli"));
    },
  },
  {
    nom: 'écran « en cours » : un échec se lit, puis se ferme',
    photo: 'en-cours-echec',
    async jouer({ page, noter, photographier }) {
      const restauration = tacheDuCoeur(1, {
        libelle: "Restauration du coffre depuis une sauvegarde faite par l'ancienne version",
        annulable: false,
        enGrand: true,
      });
      await emettre(page, 'tache', restauration);
      const fermer = bouton(carte(page), 'Continuer en arrière-plan');
      await fermer.focus();
      noter(si((await bouton(carte(page), 'Annuler').count()) > 0, '« Annuler » se propose alors que rien ne s’arrête'));
      await emettre(page, 'tache', { ...restauration, etape: 'echec', detail: `${RESTAURATION_REFUSEE} `.repeat(6) });
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(await page.evaluate(couverture));
      noter(si((await carte(page).getByRole('progressbar').count()) > 0, "l'échec se montre comme une opération en cours"));
      noter(si((await carte(page).getByText(RESTAURATION_REFUSEE).count()) !== 1, "la raison de l'échec ne se lit pas"));
      const annonces = await page.locator('[role="status"]').allTextContents();
      noter(si(!annonces.some((a) => a.includes('échec') && a.includes(RESTAURATION_REFUSEE)), "un lecteur d'écran n'apprend pas l'échec"));
      // La tâche finie a quitté le panneau : la carte, elle, attend d'être lue.
      await page.waitForTimeout(6200);
      noter(si((await carte(page).count()) !== 1, "l'échec disparaît avant d'être lu"));
      await page.keyboard.press('Enter');
      await page.waitForTimeout(REPOS);
      noter(si((await carte(page).count()) > 0, '« Fermer » ne rend pas l’appli'));
    },
  },
  {
    nom: 'écran « en cours » : opération lancée avant l’ouverture, sous un dialogue',
    photo: 'en-cours-ouverture',
    suffixe: '?encours',
    async jouer({ page, noter, photographier }) {
      await carte(page).waitFor();
      await photographier();
      noter(si((await carte(page).getByText(/^1 min \d\d s$/).count()) !== 1, 'la durée ne compte pas depuis le début'));
      await demander(page, 1, 'Ajouter une note');
      await bouton(dialogue(page), 'Refuser').click({ trial: true });
      await page.keyboard.press('Escape');
      await page.waitForTimeout(REPOS);
      noter(si((await dialogue(page).count()) > 0, 'Échap ne ferme pas le dialogue de devant'));
      noter(si((await carte(page).count()) !== 1, "Échap ferme aussi l'écran resté derrière"));
    },
  },
  {
    nom: 'écran « en cours » derrière un dialogue de la page',
    photo: 'en-cours-dialogue',
    async jouer({ page, noter, photographier }) {
      await cliquer(page, bouton(page, 'Journal'));
      await cliquer(page, bouton(page, 'Restaurer'));
      await emettre(page, 'tache', tacheDuCoeur(1, { libelle: 'Analyse', enGrand: true }));
      await carte(page).waitFor();
      await photographier();
      // Le dialogue vit dans la page, devenue inerte : modal, il y échappe. Playwright le croit inerte lui aussi et ne
      // cliquerait pas : c'est la souris qui dit vrai.
      const annuler = await bouton(dialogue(page), 'Annuler').boundingBox();
      await page.mouse.click(annuler.x + annuler.width / 2, annuler.y + annuler.height / 2);
      await page.waitForTimeout(REPOS);
      noter(si((await dialogue(page).count()) > 0, "le dialogue de la page ne répond plus dès que l'opération la couvre"));
      noter(await page.evaluate(couverture));
      await page.keyboard.press('Escape');
      await page.waitForTimeout(REPOS);
      noter(si((await carte(page).count()) > 0, "Échap ne rend pas l'appli une fois le dialogue fermé"));
    },
  },
  {
    nom: 'écran « en cours » : le bouton encore grisé reprend le focus une fois actif',
    photo: 'en-cours-focus',
    async jouer({ page, noter, photographier }) {
      const depart = bouton(page.locator('.page'), 'Mesurer le disque');
      const griser = (oui) => depart.evaluate((e, o) => void (e.disabled = o), oui);
      const aLeFocus = () => depart.evaluate((e) => document.activeElement === e);
      const jusquAuBout = async (id) => {
        await depart.focus();
        await emettre(page, 'tache', tacheDuCoeur(id, { enGrand: true }));
        await carte(page).waitFor();
        // La commande qui a lancé l'opération n'a pas encore répondu quand la carte s'en va.
        await griser(true);
        await emettre(page, 'tache', tacheDuCoeur(id, { enGrand: true, etape: 'finie' }));
        await page.waitForTimeout(REPOS);
      };
      await jusquAuBout(1);
      noter(si(await aLeFocus(), 'un bouton grisé a le focus : ce geste ne prouve rien'));
      await griser(false);
      await page.waitForTimeout(REPOS);
      await photographier();
      noter(si(!(await aLeFocus()), 'le bouton de départ ne reprend pas le focus une fois actif'));
      await jusquAuBout(2);
      await bouton(page.locator('.menu'), 'Journal').focus();
      await griser(false);
      await page.waitForTimeout(REPOS);
      noter(si(await aLeFocus(), "le focus est repris à l'utilisateur, déjà allé ailleurs"));
    },
  },
  {
    nom: 'opération plus courte qu’une seconde',
    photo: 'en-cours-courte',
    async jouer({ page, noter, photographier }) {
      const lecture = { libelle: 'Lecture des réglages', enGrand: true };
      await emettre(page, 'tache', await page.evaluate((t) => ({ ...t, debut: Date.now() }), tacheDuCoeur(1, lecture)));
      await page.waitForTimeout(500);
      noter(si((await carte(page).count()) > 0, "l'appli s'assombrit pour une demi-seconde"));
      await page.waitForTimeout(900);
      await photographier();
      noter(si((await carte(page).count()) !== 1, "l'écran ne paraît pas après une seconde"));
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
  {
    nom: 'page qui ne peut pas s’afficher',
    photo: 'page-en-erreur',
    async jouer({ page, noter, photographier }) {
      const message = page.locator('.page [role="alert"]');
      const lignes = () => page.evaluate(() => window.banc.appels('socle_erreur_interface').map((a) => String(a.message)));
      await repondre(page, 'essai_noms', ['Alix', 'Alix']);
      await cliquer(page, bouton(page, 'Atelier'));
      await photographier();
      noter(si((await message.count()) !== 1, "rien ne dit que la page n'a pas pu s'afficher"));
      noter(si(!(await message.innerText()).includes('Atelier'), 'le message ne nomme pas la page'));
      const notees = await lignes();
      noter(si(notees.length !== 1 || !notees[0].includes('Atelier'), `au journal : ${JSON.stringify(notees)}`));
      // Le reste de l'appli marche, et une page saine ne garde rien de l'erreur de la précédente.
      await cliquer(page, bouton(page, 'Accueil'));
      noter(si((await bouton(page, 'Mesurer le disque').count()) !== 1, "l'Accueil ne s'affiche plus"));
      noter(si((await message.count()) > 0, "l'erreur de l'Atelier reste sur l'Accueil"));
      await cliquer(page, bouton(page, 'Journal'));
      noter(si((await page.locator('tbody tr').count()) === 0, "le Journal ne s'affiche plus"));
      // Rechargée sans rien changer, elle échoue encore ; la cause partie, elle s'affiche.
      await cliquer(page, bouton(page, 'Atelier'));
      await cliquer(page, bouton(message, 'Recharger la page'));
      noter(si((await message.count()) !== 1, 'une page encore cassée ne le dit plus'));
      await repondre(page, 'essai_noms', ['Alix', 'Camille']);
      await cliquer(page, bouton(message, 'Recharger la page'));
      noter(si((await message.count()) > 0, "l'erreur reste après un rechargement réussi"));
      noter(si((await page.locator('.page li', { hasText: 'Camille' }).count()) !== 1, 'la page rechargée ne se montre pas'));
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

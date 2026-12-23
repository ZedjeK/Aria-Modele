// Les deux petites fenêtres du socle, à leur taille réelle, lue dans le cœur : le menu de l'icône de notification, dont
// la hauteur suit le contenu, et la proposition d'installation. Rien n'y est coupé, le menu se tient au clavier, et ce
// que le cœur refuse s'y lit.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/** Le temps laissé à l'écran pour suivre un geste. */
const REPOS = 250;
const DOSSIER = 'C:\\Users\\essai\\Desktop\\UnDossierAuNomVraimentTresLongSansAucunTiret\\.Aria-Essai';

/** Les dimensions qu'un fichier du cœur donne à une fenêtre. */
function dimensions(fichier, motif) {
  const source = readFileSync(join(import.meta.dirname, '..', '..', 'coeur', 'src', 'fenetre', fichier), 'utf8');
  const trouve = source.match(motif);
  if (!trouve) throw new Error(`${fichier} : dimensions de la fenêtre introuvables`);
  return trouve.slice(1).map(Number);
}

/** Ce qui se coupe dans la fenêtre. Un texte du bloc qui défile (« État », le milieu de l'installation) peut être plus bas. */
function mesurer() {
  const problemes = [];
  for (const e of document.querySelectorAll('h1, p, button, label')) {
    const r = e.getBoundingClientRect();
    if (r.width === 0) continue;
    const nom = `« ${e.textContent.trim().slice(0, 40)} »`;
    if (r.left < 0 || r.right > innerWidth + 1 || e.scrollWidth > e.clientWidth + 1) problemes.push(`${nom} coupé sur le côté`);
    // Deux pixels : les accents d'une ligne serrée dépassent parfois de sa hauteur.
    if (e.scrollHeight > e.clientHeight + 2) problemes.push(`${nom} dépasse de sa ligne`);
    if (!e.closest('.etats, .contenu') && (r.top < 0 || r.bottom > innerHeight + 1)) problemes.push(`${nom} hors de la fenêtre`);
  }
  const defilant = document.querySelector('.etats, .contenu');
  if (defilant.clientHeight < 25) problemes.push(`plus de place pour ce qui défile : ${defilant.clientHeight} px`);
  return problemes;
}

const repondre = (page, commande, valeur) => page.evaluate(([c, v]) => window.banc.repondre(c, v), [commande, valeur]);
const completer = (page, commande, valeurs) =>
  page.evaluate(([c, v]) => window.banc.repondre(c, { ...window.banc.lire(c), ...v }), [commande, valeurs]);
const appels = (page, commande) => page.evaluate((c) => window.banc.appels(c), commande);
const focus = (page) => page.evaluate(() => document.activeElement?.textContent.trim() ?? '');

/** La fenêtre du menu prend la hauteur qu'il demande, comme dans le cœur. */
async function ajuster(page, largeur, maximum) {
  await page.waitForTimeout(REPOS);
  const demandes = await appels(page, 'socle_taille_menu');
  const height = Math.min(maximum, Math.max(80, demandes.at(-1).hauteur));
  await page.setViewportSize({ width: largeur, height });
  await page.waitForTimeout(REPOS);
  return height;
}

/** Le menu s'ouvre : il relit son état, puis sa fenêtre suit. */
async function ouvrirMenu(page, largeur, maximum) {
  await page.evaluate(() => window.banc.emettre('etat-icone', true));
  return ajuster(page, largeur, maximum);
}

async function menu(ouvrirPage, adresse, photo, noter) {
  const [largeur] = dimensions('icone.rs', /LARGEUR_MENU: f64 = ([\d.]+)/);
  const [maximum] = dimensions('icone.rs', /HAUTEUR_MENU_MAX: f64 = ([\d.]+)/);
  const page = await ouvrirPage({ viewport: { width: largeur, height: maximum } });
  const erreurs = [];
  page.on('pageerror', (e) => erreurs.push(e.message));
  await page.goto(`${adresse}?fenetre=menu`);
  await page.waitForSelector('.menu .ligne');
  await ouvrirMenu(page, largeur, maximum);
  await photo(page, 'menu-icone');
  noter("menu de l'icône", [...erreurs, ...(await page.evaluate(mesurer))]);

  // Au clavier : la première ligne, la dernière, puis Échap range le menu.
  const premiere = await focus(page);
  await page.keyboard.press('End');
  const derniere = await focus(page);
  await page.keyboard.press('Escape');
  const actions = (await appels(page, 'socle_action_menu')).map((a) => a.action);
  noter("menu de l'icône, clavier", [
    ...(premiere === 'Ouvrir Aria Essai' ? [] : [`la première ligne n'a pas le focus : « ${premiere} »`]),
    ...(derniere === 'Quitter Aria Essai' ? [] : [`Fin ne va pas à la dernière ligne : « ${derniere} »`]),
    ...(actions.join() === 'ranger' ? [] : [`Échap ne range pas le menu : ${actions.join() || 'rien'}`]),
  ]);

  // Une action que l'appli refuse : la raison se lit dans le menu, en entier.
  await page.evaluate((m) => window.banc.refuser('socle_action_menu_appli', m), `capture impossible : ${DOSSIER}\\captures ne s'écrit pas`);
  await page.getByRole('menuitem', { name: "Capturer l'écran", exact: true }).click();
  await ajuster(page, largeur, maximum);
  await photo(page, 'menu-icone-refus');
  const raison = await page.locator('.etats .etat').first().textContent();
  noter("menu de l'icône, action refusée", [
    ...(/capture impossible/i.test(raison) ? [] : [`la raison ne se lit pas en tête du bloc « État » : « ${raison.trim().slice(0, 60)} »`]),
    ...(await page.evaluate(mesurer)),
  ]);

  // Trente états : le menu s'arrête à sa hauteur maximale, seul « État » défile, et « Quitter » reste à l'écran.
  await completer(page, 'socle_etat_menu', {
    lignes: Array.from({ length: 30 }, (_, i) => ({ ton: i % 3 ? 'repos' : 'actif', texte: `Service ${i + 1} : en marche` })),
  });
  const hauteur = await ouvrirMenu(page, largeur, maximum);
  await photo(page, 'menu-icone-plein');
  noter("menu de l'icône plein", [
    ...(hauteur === maximum ? [] : [`${hauteur} px de haut, au lieu de ${maximum}`]),
    ...(await page.evaluate(mesurer)),
  ]);
  await page.close();
}

async function installation(ouvrirPage, adresse, photo, noter) {
  const [width, height] = dimensions('installation.rs', /inner_size\(([\d.]+), ([\d.]+)\)/);
  const cas = [
    ['première installation', 'installation', {}],
    ['version remplacée', 'installation-remplacee', { versionInstallee: '0.0.9', raccourciExistant: 'a-nous' }],
    [
      'ancienne version mise de côté, raccourci pris',
      'installation-chargee',
      { reservee: true, miseDeCote: `${DOSSIER}\\programme.avant-2026-11-29_18-07-09`, raccourciExistant: 'ailleurs' },
    ],
  ];
  for (const [nom, fichier, valeurs] of cas) {
    const page = await ouvrirPage({ viewport: { width, height } });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(`${adresse}?fenetre=installation&${new URLSearchParams({ installation: JSON.stringify(valeurs) })}`);
    await page.waitForSelector('.dialogue .code');
    await page.waitForTimeout(REPOS);
    await photo(page, fichier);
    noter(`installation, ${nom}`, [...erreurs, ...(await page.evaluate(mesurer))]);
    // L'installation échoue : la raison, longue, se lit sans défiler, et les boutons resservent.
    await page.evaluate((m) => window.banc.refuser('socle_installer', m), `copie vers ${DOSSIER}\\programme\\Aria-Essai.exe : Espace insuffisant sur le disque. (os error 112)`);
    await page.getByRole('button', { name: 'Installer', exact: true }).click();
    await page.waitForTimeout(REPOS);
    await photo(page, `${fichier}-refusee`);
    noter(`installation, ${nom}, échec`, [
      ...((await page.getByRole('status').textContent()).includes('Espace insuffisant') ? [] : ["la raison de l'échec ne se lit pas"]),
      ...((await page.getByRole('button', { name: 'Installer', exact: true }).isEnabled()) ? [] : ['« Installer » reste grisé']),
      ...(await page.evaluate(mesurer)),
    ]);
    await page.close();
  }
}

/** Contrôle les deux fenêtres ; `noter` écrit chaque résultat et compte les problèmes. */
export async function essayerPetitesFenetres(ouvrirPage, adresse, captures, noter) {
  const photo = (page, nom) => page.screenshot({ path: join(captures, `${nom}.png`) });
  await menu(ouvrirPage, adresse, photo, noter);
  await installation(ouvrirPage, adresse, photo, noter);
}

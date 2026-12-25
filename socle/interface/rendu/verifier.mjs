// Banc de rendu du socle : compile l'appli d'essai (rendu/), la montre dans un navigateur à cinq tailles, de la plus
// petite fenêtre (900 × 600) au plein écran 2560 × 1440, sur l'Accueil, une page large (Atelier),
// l'Éditeur (pleine hauteur), le Journal et les Paramètres, et vérifie :
// - rien ne déborde sur le côté, dialogue « Restaurer » du Journal compris, et ses boutons se voient sans défiler ;
// - les pages tiennent dans 1100 px, sauf la page large, qui les dépasse quand l'écran le permet ;
// - la barre de titre reste sur une ligne ;
// - le chemin et chaque pastille de la barre de titre restent sur une ligne ;
// - les pastilles ne passent pas sous les boutons de la fenêtre, et le chemin garde une place lisible ;
// - chaque case à cocher garde la première ligne de son texte à côté d'elle, dit son aide après son nom, et
//   revient à l'état réel après un refus ;
// - les boutons d'une ligne de raccourci restent sur la même ligne ;
// - le fond de chaque sous-onglet remplit son bouton, son nom tient sur une ligne et ne touche pas l'encoche ;
// - serrés dans un volet de 360 px, six sous-onglets tiennent sur deux rangées ;
// - au clavier, les flèches, Début et Fin passent d'un sous-onglet à l'autre, et Tab n'en visite qu'un ;
// - le message de la ligne d'état se voit là où l'on agit, sur une page qui défile ;
// - un message long passe à la ligne sans dépasser de son cadre ;
// - au clavier, le contour de focus se détache du bouton orange, de la barre de titre, de la croix rouge et d'un choix
//   du menu déroulant ;
// - un lecteur d'écran entend le début et la fin d'une tâche longue, pas chacun de ses pas ;
// - une page s'ouvre en haut, même quand la précédente avait défilé ;
// - les gestes qui échouent dans un dialogue, l'écran « en cours », les noms en double et une page qui ne peut pas
//   s'afficher (gestes.mjs) ;
// - le menu de l'icône et la proposition d'installation, à leur taille réelle : rien n'y est coupé, et ce que le cœur
//   refuse s'y lit (petites.mjs) ;
// - pendant la capture d'un raccourci, un appui sans Ctrl, Alt ni Win dit ce qui manque ;
// - près du bas de la fenêtre, la liste d'un menu déroulant s'ouvre au-dessus de son bouton, entière ;
// - un travail répété s'arrête fenêtre cachée et repart à son retour ;
// - la politique de sécurité du squelette (CSP), que ce banc applique comme la vraie fenêtre, ne refuse rien de ce que
//   le socle affiche ; ce qu'elle refuse à une appli va au journal ;
// - toute la bande du haut (menu compris) attrape la fenêtre, sauf les trois boutons de droite, selon les règles de
//   data-tauri-drag-region de Tauri (drag.js).
// Les photos vont dans rendu/captures. Navigateur : Edge sous Windows (toujours installé, y compris sous
// EdgeCore\<version>), sinon Chrome ; la variable ARIA_NAVIGATEUR donne le chemin d'un autre exécutable. Code de
// sortie : 0 si tout passe, 1 sinon.
import { createReadStream, existsSync, mkdirSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { build } from 'vite';
import { chromium } from 'playwright-core';
import { boutonsCaches, essayerGestes, tacheDuCoeur } from './gestes.mjs';
import { essayerPetitesFenetres } from './petites.mjs';

const ici = import.meta.dirname;
const sortie = join(ici, 'dist');
const captures = join(ici, 'captures');
/** La politique de sécurité d'une appli neuve, celle que suit la vraie fenêtre. */
const POLITIQUE = JSON.parse(
  readFileSync(join(ici, '..', '..', '..', 'stacks', 'rust-tauri', 'appli', 'tauri.conf.json'), 'utf8'),
).app.security.csp;

const TAILLES = [
  [900, 600],
  [1100, 740],
  [1366, 768],
  [1920, 1080],
  [2560, 1440],
];
const PAGES = [
  ['accueil', null],
  ['atelier', 'Atelier'],
  ['editeur', 'Éditeur'],
  ['journal', 'Journal'],
  ['parametres', 'Paramètres'],
];

/** Les mesures, faites dans la page : renvoie la liste des problèmes trouvés. */
function mesurer() {
  const problemes = [];
  const largeur = document.documentElement.clientWidth;
  const nom = (e) => `${e.tagName.toLowerCase()}${e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).join('.') : ''}`;

  for (const e of document.querySelectorAll('body *')) {
    const r = e.getBoundingClientRect();
    if (r.width > 0 && r.height > 0 && r.right > largeur + 1) {
      problemes.push(`déborde à droite de ${Math.round(r.right - largeur)} px : ${nom(e)}`);
      break;
    }
  }

  const contenu = document.querySelector('.page');
  if (!contenu) problemes.push('page introuvable');
  else {
    const l = contenu.getBoundingClientRect().width;
    const large = contenu.classList.contains('large');
    if (!large && l > 1101) problemes.push(`page de ${Math.round(l)} px, au-delà de 1100`);
    if (large && largeur >= 1900 && l <= 1101) problemes.push(`page large restée à ${Math.round(l)} px sur un écran de ${largeur}`);
    if (large && l > 1761) problemes.push(`page large de ${Math.round(l)} px, au-delà de 1760`);
  }

  const barre = document.querySelector('.barre');
  if (!barre) problemes.push('barre de titre introuvable');
  else if (barre.getBoundingClientRect().height > 44.5) {
    problemes.push(`barre de titre sur plusieurs lignes (${Math.round(barre.getBoundingClientRect().height)} px)`);
  }

  // Les lignes d'un texte : le nombre de hauteurs distinctes de ses morceaux à l'écran.
  const lignes = (e) => {
    const plage = document.createRange();
    plage.selectNodeContents(e);
    const hauts = [...plage.getClientRects()].filter((r) => r.width > 0).map((r) => r.top).sort((x, y) => x - y);
    // Une nouvelle ligne commence quand un morceau est plus bas de 8 px que le précédent.
    return hauts.filter((h, i) => i === 0 || h - hauts[i - 1] > 8).length;
  };
  for (const e of document.querySelectorAll('.chemin')) {
    if (lignes(e) > 1) problemes.push(`chemin de la barre de titre sur plusieurs lignes : « ${e.textContent.trim().slice(0, 30)} »`);
  }
  for (const e of document.querySelectorAll('.etat-direct li')) {
    if (e.getBoundingClientRect().height > 32) problemes.push(`pastille sur plusieurs lignes : « ${e.textContent.trim().slice(0, 30)} »`);
  }

  // Chaque case à cocher, quelle que soit sa classe : la première ligne de son texte est à côté d'elle.
  for (const caseACocher of document.querySelectorAll('label input[type="checkbox"]')) {
    const etiquette = caseACocher.closest('label');
    const promenade = document.createTreeWalker(etiquette, NodeFilter.SHOW_TEXT);
    let texte = null;
    while (promenade.nextNode()) {
      if (promenade.currentNode.textContent.trim()) {
        texte = promenade.currentNode;
        break;
      }
    }
    if (!texte) continue;
    const plage = document.createRange();
    plage.selectNodeContents(texte);
    const premiere = [...plage.getClientRects()].find((r) => r.width > 0);
    const a = caseACocher.getBoundingClientRect();
    if (premiere && (premiere.left < a.right - 1 || Math.abs(premiere.top + premiere.height / 2 - (a.top + a.height / 2)) > 12)) {
      problemes.push(`case séparée de son texte : « ${etiquette.textContent.trim().slice(0, 40)} »`);
    }
  }

  for (const ligne of document.querySelectorAll('.raccourci')) {
    const hauts = [...ligne.querySelectorAll('button')].map((b) => Math.round(b.getBoundingClientRect().top));
    if (hauts.length > 1 && Math.max(...hauts) - Math.min(...hauts) > 2) {
      problemes.push(`boutons d'un raccourci sur deux lignes : « ${ligne.textContent.trim().slice(0, 30)} »`);
    }
  }

  const etat = document.querySelector('.etat-direct');
  const boutons = document.querySelector('.barre .boutons');
  if (etat && boutons) {
    const visibles = [...etat.querySelectorAll('li')].map((li) => li.getBoundingClientRect()).filter((r) => r.width > 0);
    const bord = Math.min(etat.getBoundingClientRect().right, Math.max(...visibles.map((r) => r.right)));
    if (bord > boutons.getBoundingClientRect().left + 1) problemes.push('pastilles sous les boutons de la fenêtre');
  }
  const chemin = document.querySelector('.chemin');
  if (chemin && chemin.getBoundingClientRect().width < 80) {
    problemes.push(`chemin réduit à ${Math.round(chemin.getBoundingClientRect().width)} px`);
  }

  // Sous un titre, le sous-titre garde son écart, dans une page comme dans une ZoneDepot.
  const titre = document.querySelector('.page h1');
  const sousTitre = document.querySelector('.page .sous-titre');
  if (titre && sousTitre && sousTitre.getBoundingClientRect().top - titre.getBoundingClientRect().bottom < 4) {
    problemes.push('sous-titre collé au titre');
  }
  const etire = document.querySelector('.page .panneau.etire');
  const ligneEtat = document.querySelector('.page > .etat');
  if (etire && ligneEtat) {
    const r = etire.getBoundingClientRect();
    if (r.height < 150) problemes.push(`panneau étiré écrasé à ${Math.round(r.height)} px`);
    if (r.bottom > ligneEtat.getBoundingClientRect().top + 1) problemes.push("panneau étiré par-dessus la ligne d'état");
  }
  const contenuMenu = document.querySelector('.menu > .contenu');
  if (contenuMenu && contenuMenu.getBoundingClientRect().height < 130) {
    problemes.push(`contenu du menu écrasé à ${Math.round(contenuMenu.getBoundingClientRect().height)} px`);
  }

  for (const onglet of document.querySelectorAll('.onglets .onglet')) {
    const fond = onglet.querySelector('span');
    const vide = onglet.getBoundingClientRect().height - fond.getBoundingClientRect().height;
    if (vide > 3) problemes.push(`sous-onglet « ${fond.textContent} » : ${Math.round(vide)} px de barres autour du fond`);
    if (fond.getBoundingClientRect().height > 50) problemes.push(`sous-onglet « ${fond.textContent} » sur deux lignes`);
    // L'encoche coupe le coin haut droit sur 10 px : la distance du coin du texte à cette diagonale.
    const plage = document.createRange();
    plage.selectNodeContents(fond);
    const [texte, cadre] = [plage.getBoundingClientRect(), fond.getBoundingClientRect()];
    const ecart = (cadre.right - 10 + (texte.top - cadre.top) - texte.right) / Math.SQRT2;
    if (ecart < 4) problemes.push(`sous-onglet « ${fond.textContent} » à ${ecart.toFixed(1)} px de son encoche`);
  }
  const serres = document.querySelectorAll('.volet .onglet');
  const rangees = new Set([...serres].map((o) => Math.round(o.getBoundingClientRect().top))).size;
  if (rangees > 2) problemes.push(`${serres.length} sous-onglets serrés sur ${rangees} rangées`);

  // Les règles de Tauri (drag.js) : un élément cliquable sans l'attribut bloque ; "deep" attrape tout le sous-arbre ;
  // l'attribut nu n'attrape que l'élément lui-même.
  const cliquables = new Set(['A', 'BUTTON', 'INPUT', 'SELECT', 'TEXTAREA', 'LABEL', 'SUMMARY']);
  const roles = new Set(['button', 'link', 'menuitem', 'tab', 'checkbox', 'radio', 'switch', 'option']);
  const attrape = (cible) => {
    for (let e = cible; e; e = e.parentElement) {
      const attr = e.getAttribute('data-tauri-drag-region');
      const cliquable =
        cliquables.has(e.tagName) ||
        (e.hasAttribute('tabindex') && e.getAttribute('tabindex') !== '-1') ||
        roles.has(e.getAttribute('role'));
      if (cliquable && attr === null) return false;
      if (attr === null) continue;
      if (attr === 'false') return false;
      if (attr === 'deep') return true;
      return e === cible;
    }
    return false;
  };
  // Les trois boutons de la barre (3 × 46 px) restent à part.
  const fin = largeur - 3 * 46 - 4;
  const trous = [];
  for (const y of [6, 22, 38]) {
    for (let x = 2; x < fin; x += 16) {
      const e = document.elementFromPoint(x, y);
      if (!e || !attrape(e)) trous.push(`${x},${y} (${e ? nom(e) : 'rien'})`);
    }
  }
  if (trous.length) problemes.push(`bande du haut qui n'attrape pas la fenêtre en ${trous.length} points, dont ${trous.slice(0, 3).join(' ; ')}`);

  return problemes;
}

/** Le dialogue ouvert : tout son cadre dans la fenêtre, sans défilement sur le côté. Ses boutons : `boutonsCaches`. */
function mesurerDialogue() {
  const cadre = document.querySelector('dialog[open] .cadre');
  if (!cadre) return ['dialogue introuvable'];
  const problemes = [];
  const r = cadre.getBoundingClientRect();
  if (r.left < -1 || r.right > innerWidth + 1 || r.top < -1 || r.bottom > innerHeight + 1) {
    problemes.push(`cadre hors de la fenêtre : ${Math.round(r.left)}..${Math.round(r.right)} sur ${innerWidth}`);
  }
  const titre = cadre.querySelector('h2').getBoundingClientRect();
  const devant = document.elementFromPoint(titre.left + 40, titre.top + titre.height / 2);
  if (!devant || !cadre.contains(devant)) problemes.push('titre du dialogue caché');
  const zones = [...cadre.querySelectorAll('.dedans, .dedans > .contenu')];
  if (zones.some((z) => z.scrollWidth > z.clientWidth + 1)) problemes.push('contenu plus large que le dialogue');
  return problemes;
}

/** Au clavier, le dialogue ouvert garde le focus : Tab et Maj+Tab n'atteignent jamais la page derrière lui. */
async function mesurerFocus(page) {
  for (const touche of ['Tab', 'Shift+Tab']) {
    for (let i = 0; i < 12; i += 1) {
      await page.keyboard.press(touche);
      // `body` : le focus est passé au navigateur, rien de la page n'est atteint.
      const dehors = await page.evaluate(() => {
        const actif = document.activeElement;
        const cadre = document.querySelector('dialog[open]');
        if (!actif || actif === document.body || cadre?.contains(actif)) return null;
        return `${actif.tagName.toLowerCase()} « ${actif.textContent.trim().slice(0, 30)} »`;
      });
      if (dehors) return [`${touche} sort du dialogue : ${dehors}`];
    }
  }
  return [];
}

/** Au clavier : ce que le rôle « tablist » promet, à partir du premier sous-onglet, ouvert. */
async function mesurerOnglets(page) {
  const problemes = [];
  const liste = page.locator('.onglets').first();
  const noms = await liste.getByRole('tab').allTextContents();
  await liste.getByRole('tab').first().focus();
  for (const [touche, attendu] of [
    ['ArrowRight', noms[1]],
    ['End', noms.at(-1)],
    ['ArrowRight', noms[0]],
    ['ArrowLeft', noms.at(-1)],
    ['Home', noms[0]],
  ]) {
    await page.keyboard.press(touche);
    const ou = await liste.evaluate((e) => ({
      ouvert: e.querySelector('[aria-selected="true"]')?.textContent,
      focus: document.activeElement?.textContent,
    }));
    if (ou.ouvert !== attendu || ou.focus !== attendu) {
      problemes.push(`${touche} : « ${ou.ouvert} » ouvert et focus sur « ${ou.focus} », au lieu de « ${attendu} »`);
    }
  }
  await page.keyboard.press('Tab');
  if (await liste.evaluate((e) => e.contains(document.activeElement))) problemes.push("Tab s'arrête sur un second sous-onglet");
  return problemes;
}

/** Après un geste qui donne un message : la ligne d'état se lit dans la fenêtre, sans défiler. */
function mesurerEtat() {
  const etat = document.querySelector('.page > .etat');
  if (!etat || !etat.textContent.trim()) return ["pas de message dans la ligne d'état"];
  if (etat.scrollHeight > etat.clientHeight + 1) {
    return [`message qui dépasse de son cadre : ${etat.scrollHeight} px de texte dans ${etat.clientHeight}`];
  }
  const r = etat.getBoundingClientRect();
  if (r.top < 0 || r.bottom > innerHeight + 1) return [`ligne d'état hors de vue : ${Math.round(r.top)} px sur ${innerHeight}`];
  const devant = document.elementFromPoint(r.left + 10, r.top + r.height / 2);
  return devant && etat.contains(devant) ? [] : ["ligne d'état cachée sous le contenu de la page"];
}

/** Au clavier : le contour de focus du bouton orange et de ceux de la fenêtre se détache de ce qu'il entoure. */
async function mesurerContours(page) {
  // Une touche d'abord : le navigateur ne montre le focus qu'au clavier.
  await page.keyboard.press('Tab');
  return page.evaluate(() => {
    const lumiere = (couleur) => {
      const canaux = couleur.match(/[\d.]+/g).slice(0, 3).map((c) => c / 255);
      const [r, v, b] = canaux.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * v + 0.0722 * b;
    };
    const contraste = (a, b) => {
      const [clair, sombre] = [lumiere(a), lumiere(b)].sort((x, y) => y - x);
      return (clair + 0.05) / (sombre + 0.05);
    };
    const problemes = [];
    const juger = (nom, contour, fond) => {
      if (!contour) problemes.push(`« ${nom} » : pas de contour de focus`);
      else if (contraste(contour, fond) < 4.5) {
        problemes.push(`« ${nom} » : contour de focus à ${contraste(contour, fond).toFixed(2)} pour 1`);
      }
    };
    for (const bouton of document.querySelectorAll('.page .bouton.principal')) {
      bouton.focus();
      const dessin = getComputedStyle(bouton, '::before');
      juger(bouton.textContent.trim(), /rgba?\([^)]*\)/.exec(dessin.boxShadow)?.[0], dessin.backgroundColor);
    }
    for (const bouton of document.querySelectorAll('.barre .boutons button')) {
      bouton.focus();
      const dessin = getComputedStyle(bouton);
      const contour = dessin.outlineStyle === 'none' ? undefined : dessin.outlineColor;
      // Un fond opaque passe sous le contour, posé en dedans ; un fond transparent laisse voir celui de la fenêtre.
      const propre = dessin.backgroundColor.startsWith('rgb(') ? dessin.backgroundColor : undefined;
      juger(bouton.title, contour, propre ?? getComputedStyle(document.body).backgroundColor);
      if (propre) juger(`${bouton.title}, son dessin`, dessin.color, propre);
    }
    document.activeElement?.blur();
    return problemes;
  });
}

/** Une tâche longue avance puis finit : ce que sa zone annoncée dit à chaque fois. */
async function mesurerAnnonces(page) {
  const tache = { ...tacheDuCoeur(1), libelle: 'Chargement du modèle', detail: 'Ternary-Bonsai-2-27B-PQ2_0-instruct.gguf' };
  const dire = async (progression, etape, detail = tache.detail) => {
    await page.evaluate(
      (payload) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'tache', payload }),
      { ...tache, progression, etape, detail },
    );
    await page.waitForTimeout(150);
    return page.evaluate(() => {
      const zone = document.querySelector('.tache[role="status"], .tache [role="status"]');
      return (zone?.textContent ?? '').replace(/\s+/g, ' ').trim();
    });
  };
  const problemes = [];
  const [debut, pas] = [await dire(0.25, 'en-cours'), await dire(0.5, 'en-cours')];
  if (!debut.includes(tache.libelle)) problemes.push(`début non annoncé : « ${debut} »`);
  if (pas !== debut) problemes.push(`relue à chaque pas : « ${debut} », puis « ${pas} »`);
  const fin = await dire(1, 'finie', 'Modèle chargé');
  if (fin === pas || !fin.includes('Modèle chargé')) problemes.push(`fin non annoncée : « ${fin} »`);
  // La tâche reprend, pour les pages suivantes.
  await dire(0.24, 'en-cours');
  return problemes;
}

/** La fenêtre réduite juste sous le menu déroulant : sa liste se voit en entier, sans couvrir le bouton. */
async function mesurerListe(page, largeur, hauteur) {
  const bouton = page.getByRole('button', { name: 'Exporter', exact: true });
  const cadre = await bouton.boundingBox();
  // Un changement de taille ferme la liste : on attend qu'il soit passé avant de l'ouvrir.
  const reduite = page.evaluate(() => new Promise((ok) => addEventListener('resize', () => ok(null), { once: true })));
  await page.setViewportSize({ width: largeur, height: Math.round(cadre.y + cadre.height + 40) });
  await reduite;
  await bouton.press('Enter');
  await page.waitForTimeout(150);
  const problemes = await page.evaluate(() => {
    const liste = document.querySelector('[role="menu"]')?.getBoundingClientRect();
    const devant = document.querySelector('[aria-haspopup="menu"]').getBoundingClientRect();
    if (!liste) return ['la liste ne s’ouvre pas'];
    const choix = getComputedStyle(document.activeElement);
    if (choix.outlineStyle === 'none' || choix.outlineWidth === '0px') return ['le choix atteint n’a pas de contour de focus'];
    if (liste.top < 0 || liste.bottom > innerHeight) {
      return [`liste coupée : de ${Math.round(liste.top)} à ${Math.round(liste.bottom)} px, dans une fenêtre de ${innerHeight}`];
    }
    return liste.bottom > devant.top && liste.top < devant.bottom ? ['la liste couvre son bouton'] : [];
  });
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: largeur, height: hauteur });
  return problemes;
}

/** Un petit serveur des fichiers compilés, sur la boucle locale, port libre. */
function servir() {
  const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.woff': 'font/woff' };
  const serveur = createServer((requete, reponse) => {
    const chemin = normalize(join(sortie, decodeURIComponent(new URL(requete.url, 'http://x').pathname)));
    const fichier = chemin.startsWith(sortie) && existsSync(chemin) && statSync(chemin).isFile() ? chemin : join(sortie, 'index.html');
    reponse.writeHead(200, {
      'Content-Type': types[extname(fichier)] ?? 'application/octet-stream',
      'Content-Security-Policy': POLITIQUE,
    });
    createReadStream(fichier).pipe(reponse);
  });
  return new Promise((ok) => serveur.listen(0, '127.0.0.1', () => ok(serveur)));
}

/**
 * Edge installé sous EdgeCore\<version> (certains Windows 11), là où le canal « msedge » de Playwright ne le cherche
 * pas : la version la plus haute qui a son exe, ou rien.
 */
function edgeCore() {
  for (const programmes of [process.env['ProgramFiles(x86)'], process.env.ProgramFiles]) {
    if (!programmes) continue;
    const dossier = join(programmes, 'Microsoft', 'EdgeCore');
    if (!existsSync(dossier)) continue;
    const versions = readdirSync(dossier)
      .filter((nom) => /^\d+(\.\d+){1,3}$/.test(nom) && existsSync(join(dossier, nom, 'msedge.exe')))
      .sort((a, b) => {
        const [x, y] = [a.split('.').map(Number), b.split('.').map(Number)];
        for (let i = 0; i < Math.max(x.length, y.length); i++) {
          const ecart = (y[i] ?? 0) - (x[i] ?? 0);
          if (ecart !== 0) return ecart;
        }
        return 0;
      });
    if (versions.length > 0) return join(dossier, versions[0], 'msedge.exe');
  }
  return undefined;
}

function lancerNavigateur() {
  const options = { headless: true };
  const edgeDeCoeur = process.platform === 'win32' ? edgeCore() : undefined;
  if (process.env.ARIA_NAVIGATEUR) options.executablePath = process.env.ARIA_NAVIGATEUR;
  else if (edgeDeCoeur) options.executablePath = edgeDeCoeur;
  else options.channel = process.platform === 'win32' ? 'msedge' : 'chrome';
  return chromium.launch(options);
}

await build({ configFile: join(ici, 'vite.config.ts') });
mkdirSync(captures, { recursive: true });
const serveur = await servir();
const adresse = `http://127.0.0.1:${serveur.address().port}/`;
const navigateur = await lancerNavigateur();
/** Ce que la politique de sécurité a refusé aux pages du socle, tel que le navigateur le dit dans sa console. */
const refuses = new Set();
/** Une page neuve, dont les refus sont retenus. */
async function ouvrirPage(options) {
  const page = await navigateur.newPage(options);
  page.on('console', (m) => {
    if (m.type() === 'error' && m.text().includes('Content Security Policy')) refuses.add(m.text().slice(0, 240));
  });
  return page;
}

/** Un style écrit en dur est refusé par la politique : le journal le dit, une fois, sans l'adresse entière. */
async function mesurerRefus() {
  const page = await navigateur.newPage();
  await page.goto(adresse);
  await page.waitForSelector('.barre');
  await page.waitForTimeout(300);
  const lignes = await page.evaluate(async () => {
    for (let i = 0; i < 3; i += 1) {
      document.querySelector('.page').setAttribute('style', 'color: red');
      await new Promise((ok) => setTimeout(ok, 50));
    }
    return window.banc.appels('socle_erreur_interface').map((a) => String(a.message));
  });
  await page.close();
  if (lignes.length !== 1) return [`${lignes.length} ligne(s) au journal pour trois refus pareils`];
  return /politique de sécurité.*style-src/.test(lignes[0]) && !lignes[0].includes('://') ? [] : [`ligne inattendue : ${lignes[0]}`];
}
/** Le travail que l'appli d'essai répète toutes les 0,2 s : à son rythme, et seulement quand la fenêtre se voit. */
async function mesurerRepetition() {
  const problemes = [];
  const page = await ouvrirPage();
  page.on('pageerror', (e) => problemes.push(e.message));
  await page.goto(adresse);
  await page.waitForSelector('.barre');
  const passages = () => page.evaluate(() => Number(document.body.dataset.lectures ?? 0));
  const montrer = (visible) =>
    page.evaluate(
      (payload) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'visibilite', payload }),
      visible,
    );
  await page.waitForTimeout(700);
  const faits = await passages();
  if (faits < 2 || faits > 20) problemes.push(`${faits} passages en moins d'une seconde`);
  await montrer(false);
  const cachee = await passages();
  await page.waitForTimeout(500);
  if ((await passages()) !== cachee) problemes.push('il continue fenêtre cachée');
  await montrer(true);
  if ((await passages()) === cachee) problemes.push('il ne repart pas au retour de la fenêtre');
  await page.close();
  return problemes;
}

let echecs = 0;
/** Écrit le résultat d'un contrôle, et compte ses problèmes. */
function noter(etiquette, problemes) {
  if (problemes.length === 0) console.log(`  OK     ${etiquette}`);
  for (const p of problemes) console.log(`  ÉCHEC  ${etiquette} : ${p}`);
  echecs += problemes.length;
}

try {
  const repetition = await mesurerRepetition();
  if (repetition.length === 0) console.log('  OK     travail répété');
  for (const p of repetition) console.log(`  ÉCHEC  travail répété : ${p}`);
  echecs += repetition.length;
  // La fenêtre telle que la plupart des applis l'ont, puis avec un contenu d'appli dans le menu latéral.
  // Enfin avec une tâche longue en cours, qui ajoute sa pastille à trois autres.
  for (const [variante, suffixe] of [['', ''], ['menu-', '?menu'], ['tache-', '?menu&tache']])
  for (const [largeur, hauteur] of TAILLES) {
    const page = await ouvrirPage({ viewport: { width: largeur, height: hauteur } });
    const erreurs = [];
    page.on('pageerror', (e) => erreurs.push(e.message));
    await page.goto(adresse + suffixe);
    await page.waitForSelector('.barre');
    await page.waitForTimeout(800);
    for (const [nom, bouton] of PAGES) {
      if (bouton) {
        await page.getByRole('button', { name: bouton, exact: true }).first().click();
        await page.waitForTimeout(500);
      }
      await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-${nom}.png`) });
      const problemes = [...erreurs.splice(0), ...(await page.evaluate(mesurer))];
      const etiquette = `${variante}${largeur} × ${hauteur}, ${nom}`;
      if (problemes.length === 0) console.log(`  OK     ${etiquette}`);
      else {
        echecs += problemes.length;
        for (const p of problemes) console.log(`  ÉCHEC  ${etiquette} : ${p}`);
      }
      if (nom === 'atelier') {
        const clavier = await mesurerOnglets(page);
        if (clavier.length === 0) console.log(`  OK     ${etiquette}, clavier`);
        else {
          echecs += clavier.length;
          for (const p of clavier) console.log(`  ÉCHEC  ${etiquette}, clavier : ${p}`);
        }
      }
      if (nom === 'journal') {
        // Le dialogue de restauration, avec un chemin et un JSON longs : entièrement dans la fenêtre.
        await page.getByRole('button', { name: 'Restaurer', exact: true }).first().click();
        await page.waitForTimeout(500);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-restaurer.png`) });
        const dialogue = [
          ...(await page.evaluate(mesurerDialogue)),
          ...(await page.evaluate(boutonsCaches)),
          ...(await mesurerFocus(page)),
        ];
        if (dialogue.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, dialogue`);
        else {
          echecs += dialogue.length;
          for (const p of dialogue) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, dialogue : ${p}`);
        }
        await page.keyboard.press('Escape');
        await page.waitForTimeout(200);
        // Échap ferme, et le focus revient au bouton qui a ouvert le dialogue.
        const retour = await page.evaluate(() => {
          if (document.querySelector('dialog[open]')) return 'Échap ne ferme pas le dialogue';
          const actif = document.activeElement?.textContent.trim();
          return actif === 'Restaurer' ? null : `focus non rendu au bouton d'origine : ${actif?.slice(0, 30)}`;
        });
        if (retour) {
          echecs += 1;
          console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, dialogue : ${retour}`);
        }
      }
      if (nom === 'parametres') {
        // L'aide d'une case de l'appli se dit après son nom, pas dedans.
        const aidee = page.getByRole('checkbox', { name: 'Afficher la grille', exact: true });
        const aide = (await aidee.count())
          ? await aidee.evaluate((c) => document.getElementById(c.getAttribute('aria-describedby') ?? '')?.textContent)
          : undefined;
        if (aide?.startsWith("Visible à l'écran")) console.log(`  OK     ${etiquette}, aide d'une case`);
        else {
          echecs += 1;
          console.log(`  ÉCHEC  ${etiquette} : l'aide d'une case ne lui est pas reliée`);
        }
        // Une association que Windows refuse : la case revient à ce que le cœur dit, au lieu de rester cochée.
        const refusee = page.getByLabel('Ouvrir les fichiers .jdr');
        await refusee.click();
        await page.waitForTimeout(300);
        if (await refusee.isChecked()) {
          echecs += 1;
          console.log(`  ÉCHEC  ${etiquette} : la case d'une association refusée reste cochée`);
        } else console.log(`  OK     ${etiquette}, case refusée`);
        // Un réglage changé au milieu d'une page qui défile : « Réglages enregistrés. » se voit.
        await page.getByLabel('Chercher une nouvelle version').click();
        await page.waitForTimeout(400);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-etat.png`) });
        const etat = await page.evaluate(mesurerEtat);
        if (etat.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, ligne d'état`);
        else {
          echecs += etat.length;
          for (const p of etat) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, ligne d'état : ${p}`);
        }
        // Une erreur longue, au même endroit : elle tient entière dans son cadre.
        await page.getByRole('button', { name: 'Vérifier maintenant', exact: true }).click();
        await page.waitForTimeout(400);
        await page.screenshot({ path: join(captures, `${variante}${largeur}x${hauteur}-erreur.png`) });
        const longue = await page.evaluate(mesurerEtat);
        if (longue.length === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, erreur longue`);
        else {
          echecs += longue.length;
          for (const p of longue) console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, erreur longue : ${p}`);
        }
        // Une touche seule, pendant la capture d'un raccourci : la ligne d'état dit ce qui manque.
        await page.getByRole('button', { name: 'Changer', exact: true }).first().click();
        await page.keyboard.press('k');
        await page.waitForTimeout(200);
        const refus = await page.evaluate(() => document.querySelector('.page > .etat')?.textContent.trim() ?? '');
        noter(
          `${variante}${largeur} × ${hauteur}, raccourci refusé`,
          refus.includes('Ctrl, Alt ou Win') ? await page.evaluate(mesurerEtat) : [`rien ne dit ce qui manque : « ${refus.slice(0, 60)} »`],
        );
        await page.keyboard.press('Escape');
        // Puis tout en bas, et le Journal : il s'ouvre en haut.
        await page.evaluate(() => document.querySelector('.page').scrollTo(0, 1e6));
        await page.getByRole('button', { name: 'Journal', exact: true }).first().click();
        await page.waitForTimeout(400);
        const defile = await page.evaluate(() => Math.round(document.querySelector('.page').scrollTop));
        if (defile === 0) console.log(`  OK     ${variante}${largeur} × ${hauteur}, page ouverte en haut`);
        else {
          echecs += 1;
          console.log(`  ÉCHEC  ${variante}${largeur} × ${hauteur}, page ouverte à ${defile} px du haut`);
        }
      }
      if (nom === 'accueil') {
        noter(`${variante}${largeur} × ${hauteur}, contour de focus`, await mesurerContours(page));
        noter(`${variante}${largeur} × ${hauteur}, menu déroulant en bas`, await mesurerListe(page, largeur, hauteur));
        if (variante === 'tache-') noter(`${variante}${largeur} × ${hauteur}, tâche annoncée`, await mesurerAnnonces(page));
      }
    }
    await page.close();
  }
  echecs += await essayerGestes(ouvrirPage, adresse, captures);
  await essayerPetitesFenetres(ouvrirPage, adresse, captures, noter);
  noter('contenu refusé par la politique de sécurité, dit au journal', await mesurerRefus());
  noter('rien du socle n’est refusé par la politique de sécurité', [...refuses]);
} finally {
  await navigateur.close();
  serveur.close();
}
console.log(echecs === 0 ? 'Rendu : tout passe.' : `Rendu : ${echecs} problème(s). Photos dans ${captures}.`);
process.exit(echecs === 0 ? 0 : 1);

// Banc de rendu : simule les réponses de Tauri, puis monte l'appli d'essai. Les données ressemblent à celles d'une
// vraie appli, longues de préférence : c'est ce qui casse une mise en page.
import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { demarrer } from '../src/demarrer';
import App from './App.svelte';

// « ?fenetre=menu » ou « ?fenetre=installation » : les deux petites fenêtres du socle, à la place de la principale.
const adresse = new URLSearchParams(location.search);
mockWindows(adresse.get('fenetre') ?? 'principale');

// Un chemin long et sans tiret : il doit passer à la ligne partout où il se montre.
const DOSSIER = 'C:\\Users\\essai\\Desktop\\UnDossierAuNomVraimentTresLongSansAucunTiret\\.Aria-Essai';

const reglages = {
  format: 2,
  fond: { actif: true, vitesse: 'normale', minimum: 6, maximum: 14 },
  chercherMisesAJour: true,
  assistantVu: true,
  notifications: true,
  raccourcis: {},
  fichiersRecents: 20,
  appli: {},
};

const reponses: Record<string, unknown> = {
  socle_identite: {
    nom: 'Aria Essai',
    version: '0.1.0',
    promesse: "Vérifie ce que fait le socle, de l'installation aux mises à jour.",
    enFond: true,
    programme: 'C:\\Users\\exemple\\.Aria-Essai\\programme',
    dossier: DOSSIER,
    modules: ['fichiers', 'notifications', 'raccourcis', 'droits', 'echanges'],
    garder: [{ nom: 'models', pourquoi: 'les modèles de la version 0.27, 26 Go' }],
    contenu: ['campagnes', 'personnages'],
  },
  socle_annuler_tache: true,
  // « ?encours » : une opération lancée avant que la fenêtre s'ouvre, montrée en grand.
  socle_lire_taches: adresse.has('encours')
    ? [
        {
          id: 7,
          libelle: "Reprise des données de l'ancienne version",
          progression: null,
          detail: 'copie du dossier',
          etape: 'en-cours',
          debut: Date.now() - 75_000,
          annulable: false,
          lectureSeule: false,
          enGrand: true,
        },
      ]
    : [],
  socle_retraits: ['La règle du pare-feu'],
  socle_gardes: { garder: [{ nom: 'models', pourquoi: 'les modèles de la version 0.27, 26 Go' }], refus: null },
  socle_lire_reglages: reglages,
  socle_enregistrer_reglages: reglages,
  socle_chercher_mise_a_jour: null,
  socle_mise_a_jour_disponible: { nom: 'Aria Essai', actuelle: '0.1.0', version: '0.2.0', taille: 18_400_000 },
  socle_lire_journal: Array.from({ length: 12 }, (_, i) => ({
    date: '2026-11-29T18:07:09+01:00',
    type: ['réglages', 'sauvegarde', 'mise à jour', 'échanges'][i % 4],
    bilan:
      i % 3 === 0
        ? 'fond.vitesse : normale → rapide ; fond.maximum : 12 → 14 ; une ligne assez longue pour se replier dans sa colonne'
        : 'service sur 127.0.0.1:8500, annoncé dans le dossier commun',
  })),
  socle_lire_recents: [
    { chemin: 'C:\\Users\\exemple\\Documents\\Notes\\journal de bord.md', nom: 'journal de bord.md', existe: true },
    {
      chemin: 'C:\\Users\\exemple\\Documents\\Projets\\un dossier au nom assez long pour être coupé\\idées.md',
      nom: 'idées.md',
      existe: true,
    },
    { chemin: 'D:\\Clé USB\\ancien.md', nom: 'ancien.md', existe: false },
  ],
  socle_lister_sauvegardes: [
    {
      nom: '2026-11-29_07-30-12_1.json',
      origine: `${DOSSIER}\\conversations\\1.json`,
      taille: 8_120,
      titre: 'Un week-end en Normandie, avec un détour par Étretat, le Mont-Saint-Michel et les marais du Cotentin',
    },
    { nom: '2026-11-28_19-02-44_reglages.json', origine: `${DOSSIER}\\reglages.json`, taille: 812, titre: null },
    { nom: '2026-11-20_10-00-00_ancien.json', origine: null, taille: 96, titre: null },
  ],
  socle_comparer_sauvegarde: {
    json: true,
    differences: [
      { champ: 'format', avant: null, apres: '1' },
      {
        champ: 'messages',
        avant: null,
        apres: JSON.stringify(
          Array.from({ length: 30 }, (_, i) => ({ role: i % 2 ? 'assistant' : 'user', contenu: `Message ${i + 1}` })),
        ),
      },
    ],
  },
  socle_lire_demarrage_auto: false,
  socle_lire_associations: [
    { extension: 'md', description: 'Document Markdown', associee: true, parDefaut: false },
    { extension: 'jdr', description: 'Partie de jeu de rôle', associee: false, parDefaut: false },
  ],
  // Refusée à chaque demande, comme dans une appli pas encore installée.
  get socle_regler_association(): Promise<never> {
    return Promise.reject("l'appli n'est pas installée : elle ne peut pas encore s'associer à des fichiers");
  },
  socle_lire_raccourcis: [
    {
      id: 'capturer',
      description: "Capturer l'écran",
      combinaison: 'Ctrl+Alt+Maj+K',
      parDefaut: 'Ctrl+Alt+K',
      actif: true,
      probleme: null,
    },
    {
      id: 'noter',
      description: 'Noter une idée sans ouvrir la fenêtre',
      combinaison: '',
      parDefaut: 'Ctrl+Maj+N',
      actif: false,
      probleme: 'déjà pris par un autre programme',
    },
  ],
  socle_lire_echanges: {
    adresse: '127.0.0.1:8500',
    proposes: [
      ['lire-note', 'Lire une note', 'lecture'],
      ['ajouter-note', 'Ajouter une note', 'action'],
    ],
  },
  socle_fichiers_ouverts: [],
  // Le menu de l'icône : des lignes longues, dont un chemin sans espace, une ligne grisée et une mise à jour.
  socle_etat_menu: {
    nom: 'Aria Essai',
    lignes: [
      { ton: 'actif', texte: 'Service : 127.0.0.1:8500, annoncé dans le dossier commun' },
      { ton: 'attention', texte: `Dossier surveillé introuvable : ${DOSSIER}` },
      { ton: 'repos', texte: 'Aucune tâche' },
    ],
    agir: [
      { id: 'capturer', libelle: "Capturer l'écran", active: true },
      { id: 'pause', libelle: "Mettre la surveillance en pause jusqu'à demain matin", active: false },
    ],
    allerA: [{ id: 'atelier', libelle: 'Atelier', active: true }],
    demarrageAuto: false,
    miseAJour: '0.2.0',
  },
  socle_regler_demarrage_auto: true,
  // La proposition d'installation ; « ?installation={…} » en change des champs.
  socle_infos_installation: {
    nom: 'Aria Essai',
    version: '0.1.0',
    dossier: `${DOSSIER}\\programme`,
    reservee: false,
    versionInstallee: null,
    miseDeCote: null,
    raccourci: 'C:\\Users\\exemple\\OneDrive - Une organisation au nom assez long\\Bureau\\Aria Essai.lnk',
    raccourciExistant: 'absent',
    ...(JSON.parse(adresse.get('installation') ?? '{}') as object),
  },
  // Le panneau « Ancienne version » des Paramètres, avec un chemin long qui doit se replier.
  socle_apercu_ancienne_version: {
    repriseFaite: true,
    restes: [
      { genre: 'fichier', chemin: 'C:\\Users\\exemple\\.Aria-Essai\\Aria-Essai.exe', detail: '', taille: 68_933_632 },
      { genre: 'dossier', chemin: 'C:\\Users\\exemple\\AppData\\Local\\AriaEssai', detail: '', taille: 246_000_000 },
      { genre: 'demarrage', chemin: 'AriaEssai', detail: '"C:\\Ancien\\AriaEssai.exe" -tray', taille: 0 },
    ],
    enCours: [],
    // Déjà proposée : le banc montre les pages, sans le dialogue posé dessus à l'ouverture.
    proposee: true,
    avertissement: "L'ancienne version ne se lancera plus une fois rangée.",
  },
  // Un rangement déjà fait, encore dans les sauvegardes.
  socle_rangements_ancienne_version: [
    {
      nom: 'ancienne-version-1766800000',
      dossier: `${DOSSIER}\\sauvegardes\\ancienne-version-1766800000`,
      quand: 1_766_800_000,
      taille: 498_073_600,
      contenu: [
        { genre: 'dossier', chemin: 'ailleurs\\1-AriaEssai', detail: '', taille: 246_000_000 },
        { genre: 'fichier', chemin: 'Aria-Essai.exe', detail: '', taille: 252_073_600 },
      ],
      enCours: [],
    },
  ],
};

// Les dossiers récents, l'autre liste de la même commande.
const dossiersRecents = [
  { chemin: `${DOSSIER}\\Notes de campagne`, nom: 'Notes de campagne', existe: true },
  { chemin: 'D:\\', nom: 'D:\\', existe: false },
];

// Une recherche hors ligne : un message d'erreur assez long pour passer à la ligne, même sur un grand écran.
const horsLigne =
  'recherche impossible : Aucune connexion n’a pu être établie car l’ordinateur cible l’a expressément refusée. ' +
  '(os error 10061). Vérifie ta connexion, ton pare-feu et ton mandataire, puis recommence dans quelques minutes.';

/** Les commandes que le cœur refuse, avec le message de l'erreur. */
const refus = new Map<string, string>([['socle_chercher_mise_a_jour', horsLigne]]);

/** Les commandes reçues, dans l'ordre. */
const appels: { commande: string; args: unknown }[] = [];

/** Ce que gestes.mjs change ou lit pendant un essai : la réponse d'une commande, son refus, un événement du cœur. */
const banc = {
  lire: (commande: string): unknown => reponses[commande],
  repondre: (commande: string, valeur: unknown): void => {
    refus.delete(commande);
    reponses[commande] = valeur;
  },
  refuser: (commande: string, message: string): void => void refus.set(commande, message),
  accepter: (commande: string): void => void refus.delete(commande),
  emettre: (evenement: string, charge: unknown): Promise<void> => emit(evenement, charge),
  /** Les arguments de chaque appel d'une commande, dans l'ordre. */
  appels: (commande: string): unknown[] => appels.filter((a) => a.commande === commande).map((a) => a.args),
};

declare global {
  interface Window {
    banc: typeof banc;
  }
}
window.banc = banc;

// Comme le cœur, l'enregistrement rend les réglages reçus : les réglages de l'appli gardent leur valeur à l'écran.
mockIPC(
  (commande, args) => {
    appels.push({ commande, args });
    const message = refus.get(commande);
    if (message !== undefined) return Promise.reject(message);
    if (commande === 'socle_lire_recents' && args && 'liste' in args && args.liste === 'dossiers') return dossiersRecents;
    return commande === 'socle_enregistrer_reglages' && args && 'reglages' in args
      ? args.reglages
      : (reponses[commande] ?? null);
  },
  { shouldMockEvents: true },
);

// Comme une vraie appli : polices, thème, puis la vue de la fenêtre « principale ».
demarrer(App);

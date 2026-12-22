// La fenêtre principale telle que l'utilisateur la voit : un seul état et une seule écoute pour toutes les pages, qui
// durent autant que la fenêtre.
//
// `document.hidden` ne suffit pas : WebView2 le garde à faux quand la fenêtre est réduite ou rangée dans l'icône. Le
// cœur le sait, lui : la commande `fenetreAffichee` dit l'état de départ (une appli lancée à l'ouverture de session
// démarre fenêtre cachée), puis l'événement « visibilite » dit chaque changement.
import { untrack } from 'svelte';
import { ecouter, erreurInterface, fenetreAffichee, messageErreur } from './api';

/** Ce que dit le cœur ; null tant qu'il n'a rien dit. */
let affichee: boolean | null = null;
let visible = $state(false);
let suivi: Promise<void> | null = null;

/** Les travaux à relancer au retour de la fenêtre. */
const auRetour = new Set<() => void>();

function relire(): void {
  const avant = visible;
  visible = affichee === true && !document.hidden;
  if (visible && !avant) for (const relancer of auRetour) relancer();
}

/** Suit la fenêtre. Une réponse qui n'est pas un booléen (hors de l'appli, banc de rendu) la compte affichée. */
async function suivre(): Promise<void> {
  document.addEventListener('visibilitychange', relire);
  let depart = true;
  try {
    // L'écoute avant la question : aucun changement ne se perd entre les deux.
    await ecouter<boolean>('visibilite', (etat) => {
      affichee = etat !== false;
      relire();
    });
    depart = (await fenetreAffichee()) !== false;
  } catch {
    // Le cœur ne répond pas : mieux vaut travailler pour rien que laisser une page figée.
  }
  // Un événement déjà reçu est plus récent que cette réponse.
  affichee ??= depart;
  relire();
}

/** La fenêtre principale se voit-elle ? Se lit comme un état : gabarit, `$derived`, `$effect`. */
export const visibilite = {
  /** Faux quand elle est cachée, réduite ou rangée dans l'icône, et le temps, très court, de l'apprendre au départ. */
  get visible(): boolean {
    suivi ??= suivre();
    return visible;
  },
};

/**
 * Répète `travail` tant que la fenêtre se voit : tout de suite, puis `pause` millisecondes après la fin de chaque
 * passage. Fenêtre cachée, rien ne tourne ; à son retour, il repart aussitôt. Jamais deux passages à la fois. Une erreur
 * va au journal et n'arrête pas la suite.
 *
 * Rend la fonction qui l'arrête : `onMount(() => repeterVisible(relire, 1000))`.
 */
export function repeterVisible(travail: () => unknown, pause: number): () => void {
  let minuterie: ReturnType<typeof setTimeout> | undefined;
  let enCours = false;
  let arrete = false;

  async function passer(): Promise<void> {
    if (enCours || arrete || !visibilite.visible) return;
    clearTimeout(minuterie);
    enCours = true;
    try {
      await travail();
    } catch (e) {
      void erreurInterface(messageErreur(e)).catch(() => {});
    }
    enCours = false;
    if (!arrete && visibilite.visible) minuterie = setTimeout(relancer, pause);
  }

  const relancer = () => void passer();
  auRetour.add(relancer);
  // Posée dans un `$effect`, la répétition ne doit pas le relancer à chaque état que lit son premier passage.
  untrack(relancer);
  return () => {
    arrete = true;
    clearTimeout(minuterie);
    auRetour.delete(relancer);
  };
}

// Les tâches longues de l'appli, suivies par l'événement « tache » : une seule écoute pour toute la fenêtre. Une
// tâche finie reste visible quelques secondes, le temps de lire son bilan.
import { ecouter, lireTaches, type Avancement } from './api';
import { ecran } from './en-cours.svelte';

/** Les tâches connues, par identifiant. */
export const taches = $state<Record<number, Avancement>>({});

/** Le temps pendant lequel une tâche terminée reste affichée. */
const AFFICHAGE_APRES_FIN = 6000;

let suivi: Promise<void> | null = null;

function recevoir(avancement: Avancement): void {
  taches[avancement.id] = avancement;
  ecran.recevoir(avancement);
  if (avancement.etape !== 'en-cours') {
    setTimeout(() => {
      if (taches[avancement.id]?.etape !== 'en-cours') delete taches[avancement.id];
    }, AFFICHAGE_APRES_FIN);
  }
}

async function suivre(): Promise<void> {
  // L'écoute avant la question : aucune tâche ne se perd entre les deux.
  await ecouter<Avancement>('tache', recevoir);
  for (const tache of await lireTaches()) {
    // Un événement déjà reçu est plus récent que cette réponse.
    if (!(tache.id in taches)) recevoir(tache);
  }
}

/** Commence à suivre les tâches, celles déjà lancées comprises (une seule fois par fenêtre). */
export function suivreTaches(): Promise<void> {
  return (suivi ??= suivre());
}

/** Ce qu'un lecteur d'écran entend d'une tâche : son début, puis sa fin avec son bilan. Ses pas n'y changent rien. */
export function annonceTache({ libelle, detail, etape }: Avancement): string {
  if (etape === 'en-cours') return `${libelle} : en cours.`;
  if (etape === 'annulee') return `${libelle} : annulé.`;
  return `${libelle} : ${etape === 'echec' ? 'échec' : 'fini'}. ${detail}`;
}

/** Les tâches en cours, la plus ancienne d'abord. */
export function tachesEnCours(liste: Record<number, Avancement>): Avancement[] {
  return Object.values(liste)
    .filter((t) => t.etape === 'en-cours')
    .sort((a, b) => a.id - b.id);
}

// « Démarrer avec Windows » : une seule valeur pour la page Paramètres et l'assistant, qui s'ouvre par-dessus.
import { lireDemarrageAuto, messageErreur, reglerDemarrageAuto } from './api';

/** Ce que montre la case : liée par `bind:`, elle change avant la réponse de Windows. */
export const demarrage = $state({ actif: false });

/** Relit la valeur dans Windows : elle se change aussi là-bas et dans le menu de l'icône. */
export async function relireDemarrage(): Promise<void> {
  demarrage.actif = await lireDemarrageAuto();
}

/**
 * Demande à Windows ce que montre la case, et rend la phrase à dire. Après un refus, la case montre ce que Windows a
 * vraiment, pas ce qui a été demandé.
 */
export async function reglerDemarrage(): Promise<{ texte: string; erreur: boolean }> {
  const demande = demarrage.actif;
  try {
    demarrage.actif = await reglerDemarrageAuto(demande);
    return {
      texte: demarrage.actif ? 'Démarrage avec Windows activé.' : 'Démarrage avec Windows désactivé.',
      erreur: false,
    };
  } catch (e) {
    demarrage.actif = await lireDemarrageAuto().catch(() => !demande);
    return { texte: messageErreur(e), erreur: true };
  }
}

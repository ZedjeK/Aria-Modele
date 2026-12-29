// Les restes de l'ancienne version, tels que les Paramètres et le dialogue de rangement les montrent.
import type { ApercuAncienneVersion, RangementConserve, ResteAncien } from './api';
import { octetsLisibles } from './jauge';

/** Une ligne lisible pour un reste : son chemin et sa taille, ou l'entrée de démarrage et ce qu'elle lance. */
export function ligneReste(reste: ResteAncien): string {
  if (reste.genre === 'demarrage') {
    return `Démarrage avec Windows « ${reste.chemin} » : ${reste.detail}`;
  }
  const genre = reste.genre === 'dossier' ? 'dossier' : 'fichier';
  return `${reste.chemin} (${genre}, ${octetsLisibles(reste.taille)})`;
}

/** La place que prennent les restes, entrées de démarrage comprises (elles ne pèsent rien). */
export function placeRestes(restes: ResteAncien[]): string {
  return octetsLisibles(restes.reduce((total, r) => total + r.taille, 0));
}

/** Un rangement en une ligne : le jour où il a été fait, et la place qu'il prend. */
export function ligneRangement(rangement: Pick<RangementConserve, 'quand' | 'taille'>): string {
  const jour = new Date(rangement.quand * 1000).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' });
  return `Rangée le ${jour} (${octetsLisibles(rangement.taille)})`;
}

/** Ce que le cœur ajoute au nom d'un rangement pendant qu'il l'efface (`ancienne_version::EN_COURS`). */
const EN_EFFACEMENT = '.effacement';

/** Le rangement `nom` dans une liste relue ; un effacement arrêté en route l'a renommé, il se suit sous ce nom-là. */
export function retrouver<R extends Pick<RangementConserve, 'nom'>>(rangements: readonly R[], nom: string): R | undefined {
  return rangements.find((r) => r.nom === nom) ?? rangements.find((r) => r.nom === nom + EN_EFFACEMENT);
}

/**
 * La fenêtre propose-t-elle d'elle-même de ranger l'ancienne version, à son ouverture ? Une seule fois, une fois la
 * reprise faite et s'il reste quelque chose ; ensuite le rangement reste dans les Paramètres.
 */
export function aProposer(apercu: ApercuAncienneVersion | null): boolean {
  return apercu !== null && apercu.repriseFaite && apercu.restes.length > 0 && !apercu.proposee;
}

// Échap ferme ce qui est devant, une fois par appui : tenue enfoncée, elle ne ferme pas ensuite ce qui est derrière.
//
// `repeat` ne suffit pas à le savoir. Sous le Narrateur, le relâchement de la touche se perd parfois : Windows la croit
// encore enfoncée, et l'appui suivant arrive marqué comme une répétition.

/** Entre deux répétitions d'une touche tenue, Windows attend une seconde au plus : au-delà, c'est un nouvel appui. */
const REPETITION = 1200;

/** L'instant du dernier Échap reçu. */
let dernier = -Infinity;
/** Un clic, ou Entrée sur un bouton : la touche n'est plus tenue. */
const oublier = () => void (dernier = -Infinity);

/** Cet Échap est-il un nouvel appui, et non la répétition d'une touche tenue ? À demander une seule fois par touche. */
export function nouvelEchap(e: KeyboardEvent): boolean {
  const nouveau = !e.repeat || e.timeStamp - dernier > REPETITION;
  dernier = e.timeStamp;
  window.addEventListener('click', oublier, { capture: true, once: true });
  return nouveau;
}

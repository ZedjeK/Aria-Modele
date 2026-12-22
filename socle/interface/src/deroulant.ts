// Le menu déroulant (MenuDeroulant.svelte) : la place de sa liste et le déplacement au clavier entre ses choix, sans le
// DOM.

/** Un choix du menu déroulant. */
export interface ChoixMenu<T extends string = string> {
  id: T;
  /** Le texte du choix, en casse normale. */
  libelle: string;
  /** Un choix pas encore possible : visible, mais grisé et sauté au clavier. */
  desactive?: boolean;
}

/** Entre un bouton et sa liste, en pixels. */
const ECART = 6;
/** Entre la liste et le bord de la fenêtre, en pixels. */
const BORD = 8;

/** Où ouvrir une liste, en pixels de la fenêtre. */
export interface PlaceListe {
  haut: number;
  gauche: number;
  /** Plus longue, elle défile. */
  hauteurMax: number;
}

/**
 * La place d'une liste : sous son bouton, ou au-dessus quand elle n'y tient pas et qu'il y a plus de place en haut. Elle
 * reste entière dans la fenêtre.
 */
export function placeListe(
  bouton: { top: number; bottom: number; left: number },
  liste: { width: number; height: number },
  fenetre: { width: number; height: number },
): PlaceListe {
  const dessous = fenetre.height - bouton.bottom - ECART - BORD;
  const dessus = bouton.top - ECART - BORD;
  const gauche = Math.min(bouton.left, Math.max(BORD, fenetre.width - liste.width - BORD));
  if (liste.height <= dessous || dessous >= dessus) return { haut: bouton.bottom + ECART, gauche, hauteurMax: dessous };
  return { haut: bouton.top - ECART - Math.min(liste.height, dessus), gauche, hauteurMax: dessus };
}

/**
 * L'indice du choix à atteindre depuis `courant` : `1` le suivant, `-1` le précédent (en bouclant), `'premier'` ou
 * `'dernier'`. Les choix désactivés sont sautés ; -1 si aucun choix n'est possible.
 */
export function choixVoisin(
  choix: readonly ChoixMenu[],
  courant: number,
  sens: 1 | -1 | 'premier' | 'dernier',
): number {
  const possibles = choix.map((c, i) => (c.desactive === true ? -1 : i)).filter((i) => i >= 0);
  if (possibles.length === 0) return -1;
  if (sens === 'premier') return possibles[0] ?? -1;
  if (sens === 'dernier') return possibles[possibles.length - 1] ?? -1;
  const position = possibles.indexOf(courant);
  if (position === -1) return (sens === 1 ? possibles[0] : possibles[possibles.length - 1]) ?? -1;
  const suivante = (position + sens + possibles.length) % possibles.length;
  return possibles[suivante] ?? -1;
}

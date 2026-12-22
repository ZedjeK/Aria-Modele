// Module « Raccourcis clavier globaux » : une touche appuyée dans l'interface, écrite comme le socle la lit
// (`Ctrl+Alt+K`). Même ordre, mêmes noms que la crate (src/raccourcis.rs).

/** Les touches acceptées hors lettres, chiffres et F1 à F24 : `KeyboardEvent.code` → nom du socle. */
const TOUCHES: Record<string, string> = {
  Space: 'Espace',
  PageUp: 'PagePréc',
  PageDown: 'PageSuiv',
  End: 'Fin',
  Home: 'Début',
  ArrowLeft: 'Gauche',
  ArrowUp: 'Haut',
  ArrowRight: 'Droite',
  ArrowDown: 'Bas',
  Insert: 'Inser',
  Delete: 'Suppr',
};

/** Ce qu'il faut d'une touche appuyée (un `KeyboardEvent` convient). */
export interface Appui {
  /** La place de la touche, comme sur un clavier QWERTY. */
  code: string;
  /** La touche virtuelle de Windows, qui suit la disposition du clavier ; 0 quand elle n'est pas donnée. */
  keyCode: number;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Le nom de la touche, ou null pour une touche seule de modificateur ou non prise en charge. */
export function nomDeTouche(code: string, keyCode = 0): string | null {
  // La lettre est celle de la disposition du clavier, comme la touche que Windows enregistre : en AZERTY, la place du Q
  // donne A. `keyCode` la dit (65 à 90), même avec AltGr, là où `code` ne dit que la place.
  if (keyCode >= 65 && keyCode <= 90) return String.fromCharCode(keyCode);
  const lettre = /^Key([A-Z])$/.exec(code);
  // À la place d'une lettre, une touche qui n'en est pas une (la virgule d'un AZERTY) n'est pas prise.
  if (lettre) return keyCode === 0 ? (lettre[1] ?? null) : null;
  const chiffre = /^(?:Digit|Numpad)([0-9])$/.exec(code);
  if (chiffre) return chiffre[1] ?? null;
  const fonction = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (fonction) return `F${fonction[1]}`;
  return TOUCHES[code] ?? null;
}

/**
 * La combinaison d'un appui (`Ctrl+Maj+F5`), ou null tant qu'elle n'est pas complète ou pas acceptable : une touche
 * prise en charge, et Ctrl, Alt ou Win.
 */
export function combinaisonDe(appui: Appui): string | null {
  const touche = nomDeTouche(appui.code, appui.keyCode);
  if (touche === null || !(appui.ctrlKey || appui.altKey || appui.metaKey)) return null;
  const morceaux: string[] = [];
  if (appui.ctrlKey) morceaux.push('Ctrl');
  if (appui.altKey) morceaux.push('Alt');
  if (appui.shiftKey) morceaux.push('Maj');
  if (appui.metaKey) morceaux.push('Win');
  morceaux.push(touche);
  return morceaux.join('+');
}

/** Pourquoi un appui ne convient pas ; null s'il convient, ou tant que seul un modificateur est tenu. */
export function refusAppui(appui: Appui): string | null {
  const modificateur = /^(?:Control|Shift|Alt|Meta)(?:Left|Right)$/.test(appui.code);
  if (modificateur || combinaisonDe(appui) !== null) return null;
  const touche = nomDeTouche(appui.code, appui.keyCode);
  if (touche !== null) return `Il manque Ctrl, Alt ou Win : tiens-en une en appuyant sur ${touche}.`;
  return 'Cette touche ne peut pas servir : prends une lettre, un chiffre, une flèche ou F1 à F24, avec Ctrl, Alt ou Win.';
}

// La palette des applis Aria pour ce qui se dessine hors de la feuille de style : un canvas (le motif du fond animé, une
// carte, un graphique) ne lit pas `var(--orange)`. theme.css reste la source ; palette.test.ts refuse le moindre écart.

/** Les couleurs de theme.css, sous le même nom (`--texte-2` devient `texte2`). Dans une page, préfère `var(--orange)`. */
export const PALETTE = {
  fond: '#030812',
  panneau: '#06101f',
  texte: '#ddebff',
  texte2: '#93a8c8',
  cyan: '#7df9ff',
  bleu: '#5c8bff',
  orange: '#ff8a1f',
  rouge: '#ff5c7a',
  ambre: '#ffd166',
  ligne: '#1a2d4d',
} as const;

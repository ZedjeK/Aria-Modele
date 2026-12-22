import { describe, expect, it } from 'vitest';
import { couleurTon, ligneAuClavier, ligneErreur, partRemplie } from './menu';

describe('menu de l’icône', () => {
  it('donne à chaque ton la couleur de la pastille', () => {
    expect(couleurTon('actif')).toBe('var(--cyan)');
    expect(couleurTon('attention')).toBe('var(--orange)');
    expect(couleurTon('information')).toBe('var(--bleu)');
    expect(couleurTon('repos')).toBe('#3a4d70');
  });

  it('montre une erreur comme une ligne à regarder, avec une majuscule', () => {
    expect(ligneErreur('registre inaccessible')).toEqual({ ton: 'attention', texte: 'Registre inaccessible' });
  });
});

describe('ligneAuClavier', () => {
  // Quatre lignes, la deuxième grisée.
  const grisees = [false, true, false, false];

  it('descend et monte en sautant les lignes grisées', () => {
    expect(ligneAuClavier('ArrowDown', grisees, 0)).toBe(2);
    expect(ligneAuClavier('ArrowUp', grisees, 2)).toBe(0);
  });

  it('boucle aux deux bouts', () => {
    expect(ligneAuClavier('ArrowDown', grisees, 3)).toBe(0);
    expect(ligneAuClavier('ArrowUp', grisees, 0)).toBe(3);
  });

  it('va à la première et à la dernière ligne possibles', () => {
    expect(ligneAuClavier('Home', [true, false, false], 2)).toBe(1);
    expect(ligneAuClavier('End', [false, false, true], 0)).toBe(1);
  });

  it('part d’un bout quand aucune ligne n’a le focus', () => {
    expect(ligneAuClavier('ArrowDown', grisees, -1)).toBe(0);
    expect(ligneAuClavier('ArrowUp', grisees, -1)).toBe(3);
  });

  it('ne va nulle part pour une autre touche, ou si tout est grisé', () => {
    expect(ligneAuClavier('Enter', grisees, 0)).toBe(-1);
    expect(ligneAuClavier('a', grisees, 0)).toBe(-1);
    expect(ligneAuClavier('ArrowDown', [true, true], -1)).toBe(-1);
  });
});

describe('partRemplie', () => {
  it('donne un pourcentage borné', () => {
    expect(partRemplie(0.6)).toBe('60.0%');
    expect(partRemplie(1.4)).toBe('100.0%');
    expect(partRemplie(-1)).toBe('0.0%');
  });

  it('ne donne rien sans valeur lisible', () => {
    expect(partRemplie(undefined)).toBeUndefined();
    expect(partRemplie(Number.NaN)).toBeUndefined();
  });
});

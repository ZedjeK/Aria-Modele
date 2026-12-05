import { describe, expect, it } from 'vitest';
import { pageLarge, type Famille } from './fenetre';

const familles: Famille[] = [
  { titre: 'Travail', pages: [{ id: 'editeur', titre: 'Éditeur', large: true }, { id: 'accueil', titre: 'Accueil' }] },
  { titre: 'Appli', pages: [{ id: 'journal', titre: 'Journal' }] },
];

describe('pageLarge', () => {
  it('est vraie pour une page déclarée large seulement', () => {
    expect(pageLarge(familles, 'editeur')).toBe(true);
    expect(pageLarge(familles, 'accueil')).toBe(false);
    expect(pageLarge(familles, 'journal')).toBe(false);
  });

  it('est fausse pour une page inconnue ou sans familles', () => {
    expect(pageLarge(familles, 'absente')).toBe(false);
    expect(pageLarge([], 'editeur')).toBe(false);
  });
});

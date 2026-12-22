import { describe, expect, it } from 'vitest';
import { clesPastilles, couleurTon, ligneErreur, partRemplie, type Pastille } from './menu';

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

describe('clesPastilles', () => {
  const pastille = (nom: string, id?: string): Pastille => ({ id, nom, detail: '', ton: 'actif' });

  it('distingue deux pastilles du même nom', () => {
    expect(new Set(clesPastilles([pastille('Moteur'), pastille('Moteur')])).size).toBe(2);
  });

  it('distingue deux pastilles du même identifiant', () => {
    expect(new Set(clesPastilles([pastille('Lecture', 'a'), pastille('Écriture', 'a')])).size).toBe(2);
  });

  it('distingue un nom et un identifiant qui s’écrivent pareil', () => {
    expect(new Set(clesPastilles([pastille('Moteur'), pastille('Disque', 'Moteur')])).size).toBe(2);
  });

  it('garde la clé d’une tâche quand sa jumelle finit', () => {
    const [premiere, seconde] = [pastille('Copie', 'tache-1'), pastille('Copie', 'tache-2')];
    expect(clesPastilles([seconde])).toEqual(clesPastilles([premiere, seconde]).slice(1));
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

import { describe, expect, it } from 'vitest';
import { choixVoisin, placeListe, type ChoixMenu } from './deroulant';

const choix: ChoixMenu[] = [
  { id: 'markdown', libelle: 'Markdown' },
  { id: 'html', libelle: 'HTML', desactive: true },
  { id: 'pdf', libelle: 'PDF' },
  { id: 'texte', libelle: 'Texte' },
];

describe('placeListe', () => {
  const fenetre = { width: 900, height: 600 };
  const liste = { width: 200, height: 120 };
  const bouton = (top: number, left = 40) => ({ top, bottom: top + 38, left });

  it('ouvre la liste sous le bouton quand elle y tient', () => {
    expect(placeListe(bouton(100), liste, fenetre)).toMatchObject({ haut: 144, gauche: 40 });
  });

  it('l’ouvre au-dessus près du bas de la fenêtre', () => {
    expect(placeListe(bouton(540), liste, fenetre)).toMatchObject({ haut: 414, gauche: 40 });
  });

  it('la limite au côté le plus grand quand elle ne tient ni dessous ni dessus', () => {
    const longue = { width: 200, height: 900 };
    expect(placeListe(bouton(100), longue, fenetre)).toEqual({ haut: 144, gauche: 40, hauteurMax: 448 });
    expect(placeListe(bouton(400), longue, fenetre)).toEqual({ haut: 8, gauche: 40, hauteurMax: 386 });
  });

  it('la garde dans la fenêtre près du bord droit', () => {
    expect(placeListe(bouton(100, 820), liste, fenetre).gauche).toBe(692);
  });
});

describe('choixVoisin', () => {
  it('va au suivant et au précédent en sautant les choix désactivés', () => {
    expect(choixVoisin(choix, 0, 1)).toBe(2);
    expect(choixVoisin(choix, 2, -1)).toBe(0);
  });

  it('boucle aux deux bouts', () => {
    expect(choixVoisin(choix, 3, 1)).toBe(0);
    expect(choixVoisin(choix, 0, -1)).toBe(3);
  });

  it('trouve le premier et le dernier choix possibles', () => {
    expect(choixVoisin(choix, -1, 'premier')).toBe(0);
    expect(choixVoisin(choix, -1, 'dernier')).toBe(3);
    expect(choixVoisin([{ id: 'a', libelle: 'A', desactive: true }, ...choix], -1, 'premier')).toBe(1);
  });

  it('part du bon bout quand rien n\'a encore le focus', () => {
    expect(choixVoisin(choix, -1, 1)).toBe(0);
    expect(choixVoisin(choix, -1, -1)).toBe(3);
  });

  it('rend -1 sans choix possible', () => {
    expect(choixVoisin([], -1, 1)).toBe(-1);
    expect(choixVoisin([{ id: 'a', libelle: 'A', desactive: true }], -1, 'premier')).toBe(-1);
  });
});

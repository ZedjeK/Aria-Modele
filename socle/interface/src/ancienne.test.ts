import { describe, expect, it } from 'vitest';
import { aProposer, ligneRangement, ligneReste, placeRestes, retrouver } from './ancienne';
import type { ResteAncien } from './api';

const exe: ResteAncien = { genre: 'fichier', chemin: 'C:\\.Aria-Essai\\Aria-Essai.exe', detail: '', taille: 1536 };
const dossier: ResteAncien = { genre: 'dossier', chemin: 'C:\\AriaEssai', detail: '', taille: 2048 };
const entree: ResteAncien = { genre: 'demarrage', chemin: 'AriaEssai', detail: '"C:\\Ancien\\x.exe" -tray', taille: 0 };

describe('ligneReste', () => {
  it('dit le chemin, la nature et la taille', () => {
    expect(ligneReste(exe)).toBe('C:\\.Aria-Essai\\Aria-Essai.exe (fichier, 1,5 Ko)');
    expect(ligneReste(dossier)).toBe('C:\\AriaEssai (dossier, 2 Ko)');
  });

  it('dit ce que lance une entrée de démarrage', () => {
    expect(ligneReste(entree)).toBe('Démarrage avec Windows « AriaEssai » : "C:\\Ancien\\x.exe" -tray');
  });
});

describe('placeRestes', () => {
  it('additionne les tailles', () => {
    expect(placeRestes([exe, dossier, entree])).toBe('3,5 Ko');
    expect(placeRestes([])).toBe('0 o');
  });
});

describe('ligneRangement', () => {
  it('dit le jour et la place', () => {
    const midi = new Date(2026, 11, 27, 12).getTime() / 1000;
    expect(ligneRangement({ quand: midi, taille: 2048 })).toBe('Rangée le 27 décembre 2026 (2 Ko)');
  });
});

describe('retrouver', () => {
  const nom = 'ancienne-version-1766800000';

  it('suit un rangement sous son nom', () => {
    expect(retrouver([{ nom: 'ancienne-version-1' }, { nom }], nom)).toEqual({ nom });
  });

  it("suit un effacement arrêté en route, que le cœur a renommé", () => {
    const reste = { nom: `${nom}.effacement` };
    expect(retrouver([reste], nom)).toBe(reste);
    expect(retrouver([reste], reste.nom)).toBe(reste);
  });

  it('ne prend jamais un autre rangement', () => {
    expect(retrouver([{ nom: `${nom}-2` }, { nom: `${nom}-2.effacement` }], nom)).toBeUndefined();
    expect(retrouver([], nom)).toBeUndefined();
  });
});

describe('aProposer', () => {
  const apercu = { repriseFaite: true, restes: [exe, entree], enCours: [], proposee: false };

  it('propose une fois, après la reprise, s\'il reste quelque chose', () => {
    expect(aProposer(apercu)).toBe(true);
    expect(aProposer({ ...apercu, proposee: true })).toBe(false);
    expect(aProposer({ ...apercu, repriseFaite: false })).toBe(false);
    expect(aProposer({ ...apercu, restes: [] })).toBe(false);
    expect(aProposer(null)).toBe(false);
  });

  it('propose même si l\'ancienne version tourne encore : le dialogue dit de la fermer', () => {
    expect(aProposer({ ...apercu, enCours: ['C:\\Ancien\\x.exe']})).toBe(true);
  });
});

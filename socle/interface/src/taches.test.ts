import { describe, expect, it } from 'vitest';
import type { Avancement } from './api';
import { annonceTache, tachesEnCours } from './taches.svelte';

const tache = (id: number, etape: Avancement['etape']): Avancement => ({
  id,
  libelle: `tâche ${id}`,
  progression: null,
  detail: '',
  etape,
});

describe('tachesEnCours', () => {
  it('ne garde que les tâches en cours, la plus ancienne d’abord', () => {
    const liste = { 3: tache(3, 'en-cours'), 1: tache(1, 'en-cours'), 2: tache(2, 'finie'), 4: tache(4, 'echec') };
    expect(tachesEnCours(liste).map((t) => t.id)).toEqual([1, 3]);
  });
});

describe('annonceTache', () => {
  it('dit la même chose tant que la tâche avance', () => {
    const debut = { ...tache(1, 'en-cours'), progression: 0.1, detail: '12 Mo sur 120' };
    expect(annonceTache({ ...debut, progression: 0.8, detail: '96 Mo sur 120' })).toBe(annonceTache(debut));
  });

  it('dit la fin, avec son bilan', () => {
    expect(annonceTache({ ...tache(1, 'finie'), detail: '4 fichiers copiés' })).toBe('tâche 1 : fini. 4 fichiers copiés');
    expect(annonceTache({ ...tache(1, 'echec'), detail: 'disque plein' })).toBe('tâche 1 : échec. disque plein');
    expect(annonceTache({ ...tache(1, 'annulee'), detail: '12 Mo sur 120' })).toBe('tâche 1 : annulé.');
  });
});

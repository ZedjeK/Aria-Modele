import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Avancement } from './api';
import { dureeLisible, EtatEcran } from './en-cours.svelte';

/** Une tâche en grand qui vient de commencer. */
const tache = (id: number, champs: Partial<Avancement> = {}): Avancement => ({
  id,
  libelle: `tâche ${id}`,
  progression: null,
  detail: '',
  etape: 'en-cours',
  debut: Date.now(),
  annulable: true,
  lectureSeule: false,
  enGrand: true,
  ...champs,
});

/** Un élément de la page qui reçoit le focus, comme le bouton qui a lancé l'opération. */
class FauxElement {
  isConnected = true;
  focus = vi.fn();
  blur = vi.fn();
  matches = () => false;
}

let bouton: FauxElement;
let ecran: EtatEcran;

beforeEach(() => {
  vi.useFakeTimers();
  bouton = new FauxElement();
  vi.stubGlobal('HTMLElement', FauxElement);
  vi.stubGlobal('document', { activeElement: bouton });
  vi.stubGlobal('requestAnimationFrame', (suite: () => void) => setTimeout(suite, 16));
  ecran = new EtatEcran();
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** Laisse la tâche durer assez pour que l'écran paraisse. */
const attendre = () => vi.advanceTimersByTime(1000);

describe('ce que l’écran montre', () => {
  it('ne couvre pas l’appli pour une tâche ordinaire', () => {
    ecran.recevoir(tache(1, { enGrand: false }));
    attendre();
    expect(ecran.montree).toBeNull();
  });

  it('attend une seconde, et ne montre rien d’une opération plus courte', () => {
    ecran.recevoir(tache(1));
    vi.advanceTimersByTime(999);
    expect(ecran.montree).toBeNull();
    vi.advanceTimersByTime(1);
    expect(ecran.montree?.id).toBe(1);

    const courte = new EtatEcran();
    const debut = tache(2);
    courte.recevoir(debut);
    vi.advanceTimersByTime(400);
    courte.recevoir({ ...debut, etape: 'finie' });
    attendre();
    expect(courte.montree).toBeNull();
  });

  it('paraît à l’heure même si la tâche avance entre-temps, avec son dernier état', () => {
    const debut = tache(1);
    ecran.recevoir(debut);
    vi.advanceTimersByTime(900);
    ecran.recevoir({ ...debut, progression: 0.5 });
    vi.advanceTimersByTime(100);
    expect(ecran.montree?.progression).toBe(0.5);
    ecran.recevoir({ ...debut, progression: 0.7 });
    expect(ecran.montree?.progression).toBe(0.7);
  });

  it('paraît tout de suite pour une opération déjà longue : fenêtre rouverte, ou passée en grand en route', () => {
    const ancienne = tache(1, { enGrand: false, debut: Date.now() - 8000 });
    ecran.recevoir(ancienne);
    expect(ecran.montree).toBeNull();
    ecran.recevoir({ ...ancienne, enGrand: true });
    expect(ecran.montree?.id).toBe(1);
  });

  it('montre la plus ancienne, puis passe à la suivante sans disparaître', () => {
    const premiere = tache(1);
    ecran.recevoir(tache(2));
    ecran.recevoir(premiere);
    attendre();
    expect(ecran.montree?.id).toBe(1);
    ecran.recevoir({ ...premiere, etape: 'finie', detail: '3 fichiers' });
    expect(ecran.montree?.id).toBe(2);
  });

  it('s’en va dès que l’opération finit ou s’annule, et en garde la fin pour les lecteurs d’écran', () => {
    for (const etape of ['finie', 'annulee'] as const) {
      const debut = tache(1);
      const seul = new EtatEcran();
      seul.recevoir(debut);
      attendre();
      seul.recevoir({ ...debut, etape, detail: '3 fichiers' });
      expect(seul.montree).toBeNull();
      expect(seul.derniere?.etape).toBe(etape);
    }
  });
});

describe('un échec', () => {
  it('reste jusqu’à « Fermer », puis laisse la place à ce qui tourne encore', () => {
    const debut = tache(1);
    ecran.recevoir(debut);
    attendre();
    ecran.recevoir({ ...debut, etape: 'echec', detail: 'disque plein' });
    ecran.recevoir(tache(2));
    attendre();
    expect(ecran.montree).toMatchObject({ id: 1, etape: 'echec', detail: 'disque plein' });
    ecran.quitter();
    expect(ecran.montree?.id).toBe(2);
    ecran.quitter();
    expect(ecran.montree).toBeNull();
  });

  it('ne couvre pas l’appli si l’écran n’était pas là : la page le dit', () => {
    const debut = tache(1);
    ecran.recevoir(debut);
    ecran.recevoir({ ...debut, etape: 'echec', detail: 'accès refusé' });
    attendre();
    expect(ecran.montree).toBeNull();
  });
});

describe('« Continuer en arrière-plan »', () => {
  it('rend l’appli pour tout ce qui tourne, et rien n’y revient', () => {
    const premiere = tache(1);
    ecran.recevoir(premiere);
    ecran.recevoir(tache(2));
    attendre();
    ecran.quitter();
    expect(ecran.montree).toBeNull();
    ecran.recevoir({ ...premiere, progression: 0.9 });
    ecran.recevoir({ ...premiere, etape: 'echec', detail: 'disque plein' });
    attendre();
    expect(ecran.montree).toBeNull();
    // Une opération lancée ensuite se montre comme la première fois.
    ecran.recevoir(tache(3));
    attendre();
    expect(ecran.montree?.id).toBe(3);
  });
});

describe('le focus', () => {
  it('revient à ce qui l’avait avant l’écran, même après deux opérations de suite', () => {
    const premiere = tache(1);
    ecran.recevoir(premiere);
    ecran.recevoir(tache(2));
    attendre();
    vi.stubGlobal('document', { activeElement: null });
    ecran.recevoir({ ...premiere, etape: 'finie' });
    ecran.quitter();
    ecran.rendreLeFocus();
    vi.advanceTimersByTime(20);
    expect(bouton.focus).toHaveBeenCalledOnce();
  });

  it('ne revient pas à un élément retiré de la page', () => {
    ecran.recevoir(tache(1));
    attendre();
    bouton.isConnected = false;
    ecran.rendreLeFocus();
    vi.advanceTimersByTime(20);
    expect(bouton.focus).not.toHaveBeenCalled();
  });
});

describe('dureeLisible', () => {
  it('compte en secondes, puis en minutes, puis en heures', () => {
    expect(dureeLisible(-50)).toBe('0 s');
    expect(dureeLisible(59_999)).toBe('59 s');
    expect(dureeLisible(65_000)).toBe('1 min 05 s');
    expect(dureeLisible(3_600_000)).toBe('1 h 00 min');
    expect(dureeLisible(5_520_000)).toBe('1 h 32 min');
  });
});

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

/** Le faux cœur : sa réponse à la question de départ, et ce qui reçoit l'événement « visibilite ». */
const coeur = vi.hoisted(() => ({
  depart: (): Promise<boolean> => Promise.resolve(true),
  emettre: (_affichee: boolean): void => undefined,
  ecoutes: 0,
  journal: [] as string[],
}));

vi.mock('./api', () => ({
  fenetreAffichee: () => coeur.depart(),
  ecouter: (_nom: string, rappel: (affichee: boolean) => void) => {
    coeur.ecoutes += 1;
    coeur.emettre = rappel;
    return Promise.resolve(() => undefined);
  },
  erreurInterface: (message: string) => {
    coeur.journal.push(message);
    return Promise.resolve();
  },
  messageErreur: (e: unknown) => (e instanceof Error ? e.message : String(e)),
}));

class FauxDocument extends EventTarget {
  hidden = false;

  montrer(visible: boolean) {
    this.hidden = !visible;
    this.dispatchEvent(new Event('visibilitychange'));
  }
}

let page: FauxDocument;

/** Le module à neuf, comme au lancement de l'appli. */
const lancer = () => import('./visibilite.svelte');
/** Laisse passer les réponses du cœur, sans avancer l'heure. */
const repondre = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  page = new FauxDocument();
  vi.stubGlobal('document', page);
  coeur.depart = () => Promise.resolve(true);
  coeur.ecoutes = 0;
  coeur.journal = [];
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('visibilite', () => {
  it('suit la fenêtre, réduite puis ramenée', async () => {
    const { visibilite } = await lancer();
    expect(visibilite.visible).toBe(false); // le cœur n'a pas encore répondu
    await repondre();
    expect(visibilite.visible).toBe(true);
    coeur.emettre(false);
    expect(visibilite.visible).toBe(false);
    coeur.emettre(true);
    expect(visibilite.visible).toBe(true);
  });

  it('sait qu’une appli lancée à l’ouverture de session démarre cachée', async () => {
    coeur.depart = () => Promise.resolve(false);
    const { visibilite } = await lancer();
    void visibilite.visible;
    await repondre();
    expect(visibilite.visible).toBe(false);
  });

  it('garde un événement arrivé avant la réponse de départ', async () => {
    let repondreTard: (affichee: boolean) => void = () => undefined;
    coeur.depart = () => new Promise((ok) => (repondreTard = ok));
    const { visibilite } = await lancer();
    void visibilite.visible;
    await repondre();
    coeur.emettre(false);
    repondreTard(true);
    await repondre();
    expect(visibilite.visible).toBe(false);
  });

  it('tient compte de la page cachée par le navigateur', async () => {
    const { visibilite } = await lancer();
    void visibilite.visible;
    await repondre();
    page.montrer(false);
    expect(visibilite.visible).toBe(false);
    page.montrer(true);
    expect(visibilite.visible).toBe(true);
  });

  it('compte la fenêtre visible quand le cœur ne répond pas', async () => {
    coeur.depart = () => Promise.reject(new Error('hors de l’appli'));
    const { visibilite } = await lancer();
    void visibilite.visible;
    await repondre();
    expect(visibilite.visible).toBe(true);
  });

  it('n’écoute qu’une fois, quel que soit le nombre de pages', async () => {
    const { repeterVisible, visibilite } = await lancer();
    void visibilite.visible;
    void visibilite.visible;
    repeterVisible(() => undefined, 1000)();
    repeterVisible(() => undefined, 1000)();
    await repondre();
    expect(coeur.ecoutes).toBe(1);
  });
});

describe('repeterVisible', () => {
  it('travaille tout de suite, puis après chaque pause', async () => {
    const { repeterVisible } = await lancer();
    const travail = vi.fn();
    repeterVisible(travail, 1000);
    await repondre();
    expect(travail).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(2000);
    expect(travail).toHaveBeenCalledTimes(3);
  });

  it('s’arrête fenêtre cachée, et repart aussitôt à son retour', async () => {
    const { repeterVisible } = await lancer();
    const travail = vi.fn();
    repeterVisible(travail, 1000);
    await repondre();
    coeur.emettre(false);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(travail).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);
    coeur.emettre(true);
    expect(travail).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(travail).toHaveBeenCalledTimes(3);
  });

  it('attend que la fenêtre se montre quand l’appli est lancée cachée', async () => {
    coeur.depart = () => Promise.resolve(false);
    const { repeterVisible } = await lancer();
    const travail = vi.fn();
    repeterVisible(travail, 1000);
    await vi.advanceTimersByTimeAsync(5000);
    expect(travail).not.toHaveBeenCalled();
    coeur.emettre(true);
    expect(travail).toHaveBeenCalledTimes(1);
  });

  it('ne lance jamais deux passages à la fois, même si la fenêtre part et revient', async () => {
    const { repeterVisible } = await lancer();
    let finir: () => void = () => undefined;
    const travail = vi.fn(() => new Promise<void>((ok) => (finir = ok)));
    repeterVisible(travail, 1000);
    await repondre();
    coeur.emettre(false);
    coeur.emettre(true);
    await vi.advanceTimersByTimeAsync(5000);
    expect(travail).toHaveBeenCalledTimes(1);
    finir();
    await vi.advanceTimersByTimeAsync(1000);
    expect(travail).toHaveBeenCalledTimes(2);
  });

  it('continue après une erreur, notée au journal', async () => {
    const { repeterVisible } = await lancer();
    const travail = vi.fn(() => Promise.reject(new Error('carte muette')));
    repeterVisible(travail, 1000);
    await vi.advanceTimersByTimeAsync(1000);
    expect(travail).toHaveBeenCalledTimes(2);
    expect(coeur.journal).toEqual(['carte muette', 'carte muette']);
  });

  it('s’arrête pour de bon, même pendant un passage', async () => {
    const { repeterVisible } = await lancer();
    let finir: () => void = () => undefined;
    const travail = vi.fn(() => new Promise<void>((ok) => (finir = ok)));
    const arreter = repeterVisible(travail, 1000);
    await repondre();
    arreter();
    finir();
    await vi.advanceTimersByTimeAsync(5000);
    coeur.emettre(false);
    coeur.emettre(true);
    expect(travail).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);
  });
});

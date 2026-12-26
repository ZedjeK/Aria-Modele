import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { prendreLeFocus, rendreLeFocus } from './focus';

const body = {};
/** La page, réduite à ce qui a le focus. */
const page: { body: object; activeElement: unknown } = { body, activeElement: body };
let observateurs: (() => void)[];

/** Un bouton de la page : il prend et rend le focus comme un vrai. */
class FauxElement {
  isConnected = true;
  grise = false;
  focus = vi.fn(() => {
    if (!this.grise) page.activeElement = this;
  });
  blur = vi.fn(() => {
    if (page.activeElement === this) page.activeElement = body;
  });
  matches = () => this.grise;
}

const element = () => new FauxElement() as FauxElement & HTMLElement;
/** Une image s'affiche, puis la page reprend la main. */
const image = () => vi.advanceTimersByTime(20);

beforeEach(() => {
  vi.useFakeTimers();
  observateurs = [];
  page.activeElement = body;
  vi.stubGlobal('HTMLElement', FauxElement);
  vi.stubGlobal('document', page);
  vi.stubGlobal('requestAnimationFrame', (suite: () => void) => setTimeout(suite, 16));
  vi.stubGlobal(
    'MutationObserver',
    class {
      constructor(suite: () => void) {
        observateurs.push(suite);
      }
      observe = vi.fn();
      disconnect = vi.fn();
    },
  );
});

afterEach(() => {
  image();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('le focus rendu', () => {
  it('attend une image, même quand le navigateur l’a déjà rendu', () => {
    const bouton = element();
    page.activeElement = bouton;
    rendreLeFocus(bouton);
    expect(page.activeElement).toBe(body);
    vi.advanceTimersByTime(15);
    expect(bouton.focus).not.toHaveBeenCalled();
    image();
    expect(page.activeElement).toBe(bouton);
  });

  it('ne se reprend pas à l’utilisateur, déjà allé ailleurs', () => {
    const [bouton, ailleurs] = [element(), element()];
    rendreLeFocus(bouton);
    page.activeElement = ailleurs;
    image();
    expect(page.activeElement).toBe(ailleurs);
  });

  it('ne va pas à un élément retiré de la page', () => {
    const bouton = element();
    bouton.isConnected = false;
    rendreLeFocus(bouton);
    image();
    expect(bouton.focus).not.toHaveBeenCalled();
  });

  it('revient au bouton encore grisé dès qu’il redevient actif', () => {
    const bouton = element();
    bouton.grise = true;
    rendreLeFocus(bouton);
    image();
    expect(page.activeElement).toBe(body);
    bouton.grise = false;
    observateurs.forEach((suite) => suite());
    expect(page.activeElement).toBe(bouton);
  });
});

describe('un dialogue qui en suit un autre', () => {
  it('hérite du bouton de départ, et le premier ne reprend plus le focus', () => {
    const [bouton, dialogue] = [element(), element()];
    page.activeElement = bouton;
    rendreLeFocus(bouton);
    expect(prendreLeFocus()).toBe(bouton);
    page.activeElement = dialogue;
    image();
    expect(page.activeElement).toBe(dialogue);
    page.activeElement = body;
    rendreLeFocus(bouton);
    image();
    expect(page.activeElement).toBe(bouton);
  });

  it('retient l’élément où l’utilisateur est allé entre les deux', () => {
    const [bouton, ailleurs] = [element(), element()];
    rendreLeFocus(bouton);
    page.activeElement = ailleurs;
    expect(prendreLeFocus()).toBe(ailleurs);
  });
});

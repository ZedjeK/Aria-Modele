import { describe, expect, it } from 'vitest';
import { combinaisonDe, nomDeTouche } from './raccourcis';

const appui = (code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) => ({
  code,
  // 0 : un navigateur qui ne le donne pas.
  keyCode: 0,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe('raccourcis', () => {
  it('écrit la combinaison dans l’ordre du socle', () => {
    expect(combinaisonDe(appui('KeyK', { altKey: true, ctrlKey: true }))).toBe('Ctrl+Alt+K');
    expect(combinaisonDe(appui('F5', { shiftKey: true, ctrlKey: true }))).toBe('Ctrl+Maj+F5');
    expect(combinaisonDe(appui('Space', { metaKey: true, altKey: true }))).toBe('Alt+Win+Espace');
    expect(combinaisonDe(appui('Numpad7', { ctrlKey: true }))).toBe('Ctrl+7');
  });

  it('refuse un appui incomplet ou sans Ctrl, Alt ou Win', () => {
    expect(combinaisonDe(appui('KeyK'))).toBeNull();
    expect(combinaisonDe(appui('KeyK', { shiftKey: true }))).toBeNull();
    expect(combinaisonDe(appui('ControlLeft', { ctrlKey: true }))).toBeNull();
    expect(combinaisonDe(appui('Semicolon', { ctrlKey: true }))).toBeNull();
  });

  // En AZERTY, la touche à la place du Q d'un QWERTY est le A : `code` dit la place, `keyCode` la touche que Windows
  // enregistre.
  it('écrit la lettre de la disposition du clavier, pas sa place', () => {
    const azerty = (code: string, keyCode: number) =>
      combinaisonDe({ ...appui(code, { ctrlKey: true, altKey: true }), keyCode });
    expect(azerty('KeyQ', 65)).toBe('Ctrl+Alt+A');
    expect(azerty('KeyW', 90)).toBe('Ctrl+Alt+Z');
    expect(azerty('Semicolon', 77)).toBe('Ctrl+Alt+M');
    // La virgule, à la place du M : ce n'est pas une lettre.
    expect(azerty('KeyM', 188)).toBeNull();
    // Les chiffres du haut gardent leur nom, même sans Maj.
    expect(azerty('Digit1', 49)).toBe('Ctrl+Alt+1');
  });

  it('nomme les touches prises en charge', () => {
    expect(nomDeTouche('Home')).toBe('Début');
    expect(nomDeTouche('F24')).toBe('F24');
    expect(nomDeTouche('F25')).toBeNull();
  });
});

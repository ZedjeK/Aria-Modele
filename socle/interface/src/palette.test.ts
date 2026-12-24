import { describe, expect, it } from 'vitest';
import { PALETTE } from './palette';
import theme from './theme.css?raw';

describe('PALETTE', () => {
  it('donne toutes les couleurs de theme.css, à l’identique', () => {
    const duTheme = Object.fromEntries(
      [...theme.matchAll(/^\s*--([a-z0-9-]+):\s*(#[0-9a-f]{6});/gim)].map(([, nom = '', valeur = '']) => [
        nom.replace('-', ''),
        valeur.toLowerCase(),
      ]),
    );
    expect(Object.keys(duTheme).length).toBeGreaterThan(5);
    expect(PALETTE).toEqual(duTheme);
  });
});

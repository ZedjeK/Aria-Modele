import { describe, expect, it } from 'vitest';
import { REFUS_MAX, ligneDeRefus, suivreLesRefus, type Refus } from './refus';

const refus = (valeurs: Partial<Refus> = {}): Refus => ({
  effectiveDirective: 'img-src',
  blockedURI: 'https://images.example/album/photo.png?jeton=abc',
  sourceFile: 'http://tauri.localhost/assets/index-a1b2.js?v=2',
  lineNumber: 12,
  ...valeurs,
});

/** Un événement comme celui du navigateur, que Node ne connaît pas. */
const evenement = (valeurs: Partial<Refus> = {}): Event =>
  Object.assign(new Event('securitypolicyviolation'), refus(valeurs));

describe('contenu refusé par la politique de sécurité', () => {
  it('dit la règle, l’hôte et le fichier, sans l’adresse entière', () => {
    expect(ligneDeRefus(refus())).toBe(
      'contenu refusé par la politique de sécurité : img-src, images.example (index-a1b2.js:12)',
    );
  });
  it('dit un contenu écrit dans la page, ou une adresse sans hôte', () => {
    expect(ligneDeRefus(refus({ effectiveDirective: 'style-src-attr', blockedURI: 'inline' }))).toContain('style-src-attr, inline (');
    expect(ligneDeRefus(refus({ blockedURI: 'data:image/png;base64,AAAA' }))).toContain('img-src, data (');
    expect(ligneDeRefus(refus({ blockedURI: '' }))).toContain('origine inconnue');
  });
  it('se passe du fichier quand le navigateur ne le connaît pas', () => {
    expect(ligneDeRefus(refus({ sourceFile: '', lineNumber: 0 }))).toMatch(/images\.example$/);
  });
  it('note chaque refus une fois, et s’arrête à la limite', () => {
    const cible = new EventTarget();
    const lignes: string[] = [];
    const cesser = suivreLesRefus((ligne) => lignes.push(ligne), cible);
    cible.dispatchEvent(evenement());
    cible.dispatchEvent(evenement());
    expect(lignes).toHaveLength(1);
    for (let i = 0; i < 5; i += 1) cible.dispatchEvent(evenement({ lineNumber: 20 + i }));
    expect(lignes).toHaveLength(REFUS_MAX);
    cesser();
  });
  it('n’écoute plus une fois arrêté', () => {
    const cible = new EventTarget();
    const lignes: string[] = [];
    suivreLesRefus((ligne) => lignes.push(ligne), cible)();
    cible.dispatchEvent(evenement());
    expect(lignes).toEqual([]);
  });
});

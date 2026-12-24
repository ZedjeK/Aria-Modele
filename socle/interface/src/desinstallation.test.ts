import { describe, expect, it } from 'vitest';
import type { BilanDesinstallation, Garde } from './api';
import { contenuDuDossier, texteDonnees } from './desinstallation';

const DOSSIER = 'C:\\Users\\Léa\\.Aria-Essai';
const models: Garde = { nom: 'models', pourquoi: 'les modèles de la version 0.27, 26 Go' };
const rendus: Garde = { nom: 'rendus', pourquoi: 'les images déjà faites' };

/** Un bilan, avec ce que l'appli garde ou la raison de son refus. */
function bilan(donneesEffacees: boolean, garder: Garde[] = [], refus: string | null = null): BilanDesinstallation {
  return { etapes: [], donnees: DOSSIER, aLaFermeture: true, donneesEffacees, aGarder: { garder, refus } };
}

/** Le texte tel que le dialogue le montre, ligne par ligne. */
function lu(b: BilanDesinstallation): string[] {
  const { avant, apres, gardes, conseil } = texteDonnees(b);
  const lignes = [`${avant}${b.donnees}${apres}`, ...gardes.map((g) => `${g.nom} : ${g.pourquoi}`), conseil];
  return lignes.filter((ligne) => ligne !== '');
}

describe('contenuDuDossier', () => {
  it('sans rien de déclaré, cite ce que le socle range dans le dossier', () => {
    expect(contenuDuDossier([])).toBe('réglages, journal, sauvegardes et secrets');
  });

  it('cite d\'abord ce que l\'appli y range', () => {
    expect(contenuDuDossier(['campagnes', 'personnages'])).toBe(
      'campagnes, personnages, réglages, journal, sauvegardes et secrets',
    );
  });
});

describe('texteDonnees, données effacées', () => {
  it('sans rien à garder, conseille de supprimer un dossier resté là', () => {
    expect(lu(bilan(true))).toEqual([
      `Tes données (${DOSSIER}) seront effacées une fois l'appli fermée. Si le dossier est encore là ensuite, supprime-le à la main.`,
    ]);
  });

  it('nomme le dossier gardé et ne fait supprimer que le reste', () => {
    expect(lu(bilan(true, [models]))).toEqual([
      `Tes données (${DOSSIER}) seront effacées une fois l'appli fermée, sauf ce que l'appli garde :`,
      'models : les modèles de la version 0.27, 26 Go',
      'S\'il y reste autre chose ensuite, tu peux le supprimer à la main, mais garde models.',
    ]);
  });

  it('nomme tous les dossiers gardés dans le conseil', () => {
    expect(texteDonnees(bilan(true, [models, rendus])).conseil).toBe(
      'S\'il y reste autre chose ensuite, tu peux le supprimer à la main, mais garde models et rendus.',
    );
  });
});

describe('texteDonnees, données gardées', () => {
  it('sans rien à garder, dit comment tout effacer', () => {
    expect(lu(bilan(false))).toEqual([
      `Tes données sont toujours dans ${DOSSIER}. Pour tout effacer, supprime ce dossier une fois l'appli fermée.`,
    ]);
  });

  it('avec un dossier à garder, ne conseille pas de supprimer le dossier entier', () => {
    expect(lu(bilan(false, [models]))).toEqual([
      `Tes données sont toujours dans ${DOSSIER}. Pour les effacer, vide ce dossier une fois l'appli fermée, sauf ce que l'appli garde :`,
      'models : les modèles de la version 0.27, 26 Go',
    ]);
  });

  it('quand l\'appli ne sait pas ce qu\'elle doit garder, ne conseille aucune suppression et dit pourquoi', () => {
    expect(lu(bilan(false, [], 'reglages.json ne dit pas où sont tes modèles'))).toEqual([
      `Tes données sont toujours dans ${DOSSIER}. Ne supprime pas ce dossier sans regarder ce qu'il contient : reglages.json ne dit pas où sont tes modèles`,
    ]);
  });
});

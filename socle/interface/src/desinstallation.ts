// Ce que la désinstallation dit des données : ce qu'il y a dans leur dossier, où elles sont, ce que l'appli en garde, et ce qui peut se
// supprimer à la main. Un dossier que l'appli garde n'est jamais à supprimer.
import type { BilanDesinstallation, Garde } from './api';

/** Ce que le dialogue écrit autour du chemin du dossier de données, puis sous lui. */
export interface TexteDonnees {
  avant: string;
  apres: string;
  /** Les dossiers que l'appli garde, un par ligne. */
  gardes: Garde[];
  /** Sous la liste ; vide quand il n'y a rien à ajouter. */
  conseil: string;
}

const enumeration = new Intl.ListFormat('fr', { type: 'conjunction' });

/** Ce que le dossier de données contient : d'abord ce que l'appli y range à elle, puis ce que le socle y met. */
export function contenuDuDossier(contenu: readonly string[]): string {
  return enumeration.format([...contenu, 'réglages', 'journal', 'sauvegardes', 'secrets']);
}

/** Le dossier entier n'est à supprimer que si l'appli n'y garde rien, et qu'elle a pu le dire. */
export function texteDonnees({ donneesEffacees, aGarder }: BilanDesinstallation): TexteDonnees {
  const gardes = aGarder.garder;
  if (donneesEffacees) {
    const avant = 'Tes données (';
    if (gardes.length === 0) {
      const apres =
        ') seront effacées une fois l\'appli fermée. Si le dossier est encore là ensuite, supprime-le à la main.';
      return { avant, apres, gardes, conseil: '' };
    }
    const noms = enumeration.format(gardes.map((g) => g.nom));
    return {
      avant,
      apres: ') seront effacées une fois l\'appli fermée, sauf ce que l\'appli garde :',
      gardes,
      conseil: `S'il y reste autre chose ensuite, tu peux le supprimer à la main, mais garde ${noms}.`,
    };
  }
  const avant = 'Tes données sont toujours dans ';
  if (aGarder.refus !== null) {
    const apres = `. Ne supprime pas ce dossier sans regarder ce qu'il contient : ${aGarder.refus}`;
    return { avant, apres, gardes: [], conseil: '' };
  }
  if (gardes.length === 0) {
    return { avant, apres: '. Pour tout effacer, supprime ce dossier une fois l\'appli fermée.', gardes, conseil: '' };
  }
  const apres = '. Pour les effacer, vide ce dossier une fois l\'appli fermée, sauf ce que l\'appli garde :';
  return { avant, apres, gardes, conseil: '' };
}

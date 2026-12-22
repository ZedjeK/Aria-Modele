// Les points de couleur : bloc « État » du menu de l'icône, pastilles de l'état en direct.
import type { LigneMenu, Ton } from './api';

/** La couleur du point d'une ligne « État » : la même palette que la pastille de l'icône. */
export function couleurTon(ton: Ton): string {
  switch (ton) {
    case 'actif':
      return 'var(--cyan)';
    case 'attention':
      return 'var(--orange)';
    case 'information':
      return 'var(--bleu)';
    case 'repos':
      return '#3a4d70';
  }
}

/** Une erreur montrée dans le bloc « État », à regarder. */
export function ligneErreur(message: string): LigneMenu {
  return { ton: 'attention', texte: message.charAt(0).toUpperCase() + message.slice(1) };
}

/** Une pastille de l'état en direct, en haut à droite des pages. */
export interface Pastille {
  /** Ce qui distingue la pastille d'une autre du même nom (le numéro d'une tâche) ; sans lui, son nom sert. */
  id?: string | undefined;
  nom: string;
  detail: string;
  ton: Ton;
  /** Une part de ce que suit la pastille, de 0 à 1 (la mémoire d'une carte graphique) : un fond la montre. */
  remplissage?: number | undefined;
}

/**
 * Une clé par pastille, jamais deux fois la même : son identifiant, sinon son nom, avec son rang parmi celles qui ont
 * le même. Les noms viennent de l'appli : deux pastilles du même nom se montrent toutes les deux.
 */
export function clesPastilles(pastilles: readonly Pastille[]): string[] {
  const vues = new Map<string, number>();
  return pastilles.map((pastille) => {
    const cle = pastille.id ?? pastille.nom;
    const rang = (vues.get(cle) ?? 0) + 1;
    vues.set(cle, rang);
    return `${rang}:${cle}`;
  });
}

/** La part remplie d'une pastille, en pourcentage CSS, bornée à 0-100 % ; rien sans valeur lisible. */
export function partRemplie(remplissage: number | undefined): string | undefined {
  if (remplissage === undefined || !Number.isFinite(remplissage)) return undefined;
  return `${(Math.min(1, Math.max(0, remplissage)) * 100).toFixed(1)}%`;
}

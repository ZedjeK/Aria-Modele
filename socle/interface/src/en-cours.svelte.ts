// L'écran « en cours » : une tâche que l'appli montre en grand (`Tache::en_grand`, côté cœur) couvre toute la page tant
// qu'elle tourne. Ici, laquelle, quand l'écran paraît et quand il s'en va ; EcranEnCours.svelte le dessine.
import type { Avancement } from './api';

/** Une opération plus courte ne montre rien : toute l'appli ne s'assombrit pas pour un instant. */
const AVANT_DE_PARAITRE = 1000;

export class EtatEcran {
  /** La tâche montrée, en cours ou qui vient d'échouer ; null quand l'écran n'est pas là. */
  montree = $state.raw<Avancement | null>(null);
  /** La dernière tâche montrée, gardée une fois l'écran parti : un lecteur d'écran en entend ainsi la fin. */
  derniere = $state.raw<Avancement | null>(null);

  /** Celles qui tournent et se montrent en grand, sauf celles laissées en arrière-plan. */
  private readonly voulues = new Map<number, Avancement>();
  /** Celles que l'utilisateur a laissées en arrière-plan : elles ne reviennent pas couvrir l'appli. */
  private readonly laissees = new Set<number>();
  private minuterie: ReturnType<typeof setTimeout> | undefined;
  /** Ce qui avait le focus avant l'écran. */
  private origine: Element | null = null;

  /** Un changement d'une tâche, tel que le cœur l'annonce. */
  recevoir(tache: Avancement): void {
    const { id, etape, enGrand } = tache;
    if (etape === 'en-cours' && enGrand && !this.laissees.has(id)) this.voulues.set(id, tache);
    else this.voulues.delete(id);
    if (this.montree?.id === id) {
      this.derniere = tache;
      // Une carte partie sans un mot laisserait croire que tout s'est bien passé : l'échec reste jusqu'à « Fermer ».
      if (etape === 'echec') this.montree = tache;
    }
    if (this.montree?.etape !== 'echec') this.choisir();
  }

  /** Rend l'appli : ce qui tourne continue en arrière-plan. Après un échec, laisse la place à ce qui tourne encore. */
  quitter(): void {
    if (this.montree?.etape === 'en-cours') {
      for (const id of this.voulues.keys()) this.laissees.add(id);
      this.voulues.clear();
    }
    this.choisir();
  }

  /** Rend le focus à ce qui l'avait, une fois la page de nouveau active. */
  rendreLeFocus(): void {
    const { origine } = this;
    this.origine = null;
    if (!(origine instanceof HTMLElement) || !origine.isConnected) return;
    origine.focus();
    if (!origine.matches(':disabled')) return;
    // Le bouton qui a lancé l'opération reste grisé, donc sans focus, jusqu'à la réponse de sa commande : il le reprend
    // alors, si l'utilisateur n'est pas allé ailleurs.
    const veille = new MutationObserver(() => {
      if (origine.matches(':disabled')) return;
      veille.disconnect();
      if (document.activeElement === document.body) origine.focus();
    });
    veille.observe(origine, { attributes: true, attributeFilter: ['disabled'] });
  }

  /** Montre la plus ancienne dès qu'elle a assez duré ; l'écran déjà là passe de l'une à l'autre sans disparaître. */
  private choisir(): void {
    clearTimeout(this.minuterie);
    const voulue = [...this.voulues.values()].sort((a, b) => a.id - b.id)[0];
    if (!voulue) {
      this.montree = null;
      return;
    }
    const attente = voulue.debut + AVANT_DE_PARAITRE - Date.now();
    if (this.montree || attente <= 0) this.montrer(voulue);
    else this.minuterie = setTimeout(() => this.montrer(voulue), attente);
  }

  private montrer(tache: Avancement): void {
    // Avant que la page devienne inerte et perde le focus.
    if (!this.montree) this.origine = document.activeElement;
    this.montree = tache;
    this.derniere = tache;
  }
}

/** L'écran de la fenêtre : un seul, que nourrit `suivreTaches`. */
export const ecran = new EtatEcran();

/** « 12 s », « 1 min 05 s », puis « 1 h 12 min ». */
export function dureeLisible(ms: number): string {
  const secondes = Math.max(0, Math.floor(ms / 1000));
  const minutes = Math.floor(secondes / 60);
  if (minutes === 0) return `${secondes} s`;
  if (minutes < 60) return `${minutes} min ${String(secondes % 60).padStart(2, '0')} s`;
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')} min`;
}

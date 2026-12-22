<!--
  Sous-onglets d'une page, en haut de la zone principale. Forme en encoche (coin haut droit coupé) ; l'onglet actif a
  un contour cyan et une barre épaisse dessous. Un nom tient sur une ligne ; les onglets qui ne tiennent pas sur la
  rangée passent à la suivante. Au clavier : les flèches, Début et Fin passent d'un onglet à l'autre et l'ouvrent ; Tab
  ne s'arrête que sur l'onglet ouvert.
-->
<script lang="ts">
  import { choixVoisin } from '../deroulant';

  interface Onglet {
    id: string;
    titre: string;
  }

  interface Props {
    onglets: Onglet[];
    actif: string;
    /** Des marges réduites, pour un volet étroit : plus d'onglets par rangée. */
    serree?: boolean;
  }

  let { onglets, actif = $bindable(), serree = false }: Props = $props();
  const boutons = $state<HTMLButtonElement[]>([]);
  /** Le seul arrêt de Tab : l'onglet ouvert, ou le premier si aucun ne l'est. */
  const arret = $derived(Math.max(0, onglets.findIndex((o) => o.id === actif)));

  const SENS = new Map<string, 1 | -1 | 'premier' | 'dernier'>([
    ['ArrowRight', 1],
    ['ArrowLeft', -1],
    ['Home', 'premier'],
    ['End', 'dernier'],
  ]);

  function touche(e: KeyboardEvent, rang: number) {
    const sens = SENS.get(e.key);
    if (sens === undefined || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey) return;
    const cible = choixVoisin(onglets.map((o) => ({ id: o.id, libelle: o.titre })), rang, sens);
    const onglet = onglets[cible];
    if (!onglet) return;
    e.preventDefault();
    actif = onglet.id;
    boutons[cible]?.focus();
  }
</script>

<div class="onglets" class:serree role="tablist">
  {#each onglets as onglet, i (onglet.id)}
    <button
      type="button"
      role="tab"
      class="onglet"
      class:actif={onglet.id === actif}
      aria-selected={onglet.id === actif}
      tabindex={i === arret ? 0 : -1}
      bind:this={boutons[i]}
      onclick={() => (actif = onglet.id)}
      onkeydown={(e) => touche(e, i)}
    >
      <span>{onglet.titre}</span>
      <i class="barre" aria-hidden="true"></i>
    </button>
  {/each}
</div>

<style>
  .onglets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    border-bottom: 1px solid var(--ligne);
  }

  .onglet {
    --encoche: polygon(0 0, calc(100% - 10px) 0, 100% 10px, 100% 100%, 0 100%);
    position: relative;
    /* Le fond (le span) remplit tout le bouton : sa couleur ne paraît qu'en liseré. */
    display: flex;
    max-width: 100%;
    padding: 1px;
    border: 0;
    cursor: pointer;
    clip-path: var(--encoche);
    background: var(--ligne);
    color: var(--texte-2);
    font: 700 12px var(--police);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .onglet span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    padding: 9px 22px 11px 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
    clip-path: var(--encoche);
    background: var(--panneau);
  }

  /* Le texte reste à 4 px au moins de l'encoche. */
  .serree .onglet span {
    padding: 8px 9px 9px 7px;
  }

  .barre {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 3px;
  }

  .actif {
    background: var(--cyan);
    color: var(--cyan);
  }

  .actif .barre {
    background: var(--cyan);
  }

  /* L'encoche rognerait le contour de focus : il se dessine à l'intérieur de l'onglet. */
  .onglet:focus-visible {
    outline: none;
  }

  .onglet:focus-visible span {
    box-shadow: inset 0 0 0 2px var(--ambre);
  }

  .onglet:hover:not(.actif) {
    color: var(--texte);
  }
</style>

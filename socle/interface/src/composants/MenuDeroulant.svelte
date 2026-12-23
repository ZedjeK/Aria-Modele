<!--
  Un bouton qui ouvre une courte liste de choix sous lui (un seul bouton « Exporter » pour plusieurs formats, un
  dossier parmi les récents). Forme du bouton en biais, contour cyan ; la liste est un panneau au liseré fin. Près du
  bas de la fenêtre, elle s'ouvre au-dessus du bouton ; trop longue, elle défile.

  Au clavier, comme un menu de Windows : Entrée, Espace ou Flèche bas ouvrent sur le premier choix, Flèche haut sur le
  dernier ; les flèches, Début et Fin s'y déplacent en sautant les choix grisés ; Entrée choisit ; Échap ferme et rend
  le focus au bouton ; Tab ou un clic ailleurs ferment.
-->
<script lang="ts" generics="T extends string">
  import { tick } from 'svelte';
  import { choixVoisin, placeListe, type ChoixMenu, type PlaceListe } from '../deroulant';

  interface Props {
    /** Le texte du bouton, en casse normale (« Exporter »). */
    libelle: string;
    choix: ChoixMenu<T>[];
    /** Appelé avec l'identifiant du choix ; le menu est déjà fermé. */
    surChoix: (id: T) => void;
    /** Plus bas et plus étroit, comme `Bouton petit`. */
    petit?: boolean;
    desactive?: boolean;
  }

  let { libelle, choix, surChoix, petit = false, desactive = false }: Props = $props();

  const id = $props.id();
  let ouvert = $state(false);
  let declencheur = $state<HTMLButtonElement | null>(null);
  let racine = $state<HTMLElement | null>(null);
  let liste = $state<HTMLElement | null>(null);
  let lignes = $state<(HTMLButtonElement | null)[]>([]);
  /** Au moins la largeur du bouton, en pixels. */
  let largeur = $state(0);
  /** Connue une fois la liste mesurée. */
  let place = $state<PlaceListe | null>(null);
  /** Grisé pendant qu'il a le focus, le bouton le garde sans agir, comme `Bouton`. */
  let focalise = $state(false);

  async function ouvrir(sens: 'premier' | 'dernier') {
    const cadre = declencheur?.getBoundingClientRect();
    largeur = cadre?.width ?? 0;
    place = null;
    ouvert = true;
    await tick();
    // Dans la couche du dessus : ni le cadre à coins coupés d'un panneau ni un défilement ne la rognent.
    liste?.showPopover();
    if (cadre && liste) {
      place = placeListe(cadre, liste.getBoundingClientRect(), { width: window.innerWidth, height: window.innerHeight });
      await tick();
    }
    atteindre(choixVoisin(choix, -1, sens));
  }

  /** Le focus sur un choix : seule la liste défile jusqu'à lui, un défilement de la page la fermerait. */
  function atteindre(rang: number) {
    lignes[rang]?.focus({ preventScroll: true });
    lignes[rang]?.scrollIntoView({ block: 'nearest' });
  }

  function fermer(rendreLeFocus: boolean) {
    ouvert = false;
    if (rendreLeFocus) declencheur?.focus();
  }

  // La liste est placée une fois, à l'ouverture : un défilement ou un changement de taille la ferme.
  $effect(() => {
    if (!ouvert) return;
    const surDeplacement = (e: Event) => {
      if (e.target !== liste) fermer(false);
    };
    document.addEventListener('scroll', surDeplacement, true);
    window.addEventListener('resize', surDeplacement);
    return () => {
      document.removeEventListener('scroll', surDeplacement, true);
      window.removeEventListener('resize', surDeplacement);
    };
  });

  function choisir(element: ChoixMenu<T>) {
    if (element.desactive === true) return;
    fermer(true);
    surChoix(element.id);
  }

  function toucheDeclencheur(e: KeyboardEvent) {
    if (desactive) return;
    if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void ouvrir('premier');
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      void ouvrir('dernier');
    }
  }

  function toucheListe(e: KeyboardEvent) {
    const courant = lignes.findIndex((l) => l === document.activeElement);
    let cible = -1;
    if (e.key === 'ArrowDown') cible = choixVoisin(choix, courant, 1);
    else if (e.key === 'ArrowUp') cible = choixVoisin(choix, courant, -1);
    else if (e.key === 'Home') cible = choixVoisin(choix, courant, 'premier');
    else if (e.key === 'End') cible = choixVoisin(choix, courant, 'dernier');
    else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      fermer(true);
      return;
    } else if (e.key === 'Tab') {
      fermer(false);
      return;
    } else return;
    e.preventDefault();
    atteindre(cible);
  }

  /** Un clic hors du bouton et de sa liste la ferme. */
  function clicAilleurs(e: PointerEvent) {
    if (ouvert && racine && e.target instanceof Node && !racine.contains(e.target)) fermer(false);
  }
</script>

<svelte:window onpointerdown={clicAilleurs} />

<div class="deroulant" bind:this={racine}>
  <button
    type="button"
    class={['declencheur', { petit }]}
    aria-haspopup="menu"
    aria-expanded={ouvert}
    aria-controls={`${id}-liste`}
    disabled={desactive && !focalise}
    aria-disabled={desactive && focalise ? true : undefined}
    bind:this={declencheur}
    onfocus={() => (focalise = true)}
    onblur={(e) => (focalise = document.activeElement === e.currentTarget)}
    onclick={() => {
      if (ouvert) fermer(false);
      else if (!desactive) void ouvrir('premier');
    }}
    onkeydown={toucheDeclencheur}
  >
    <span>{libelle}</span>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 4l4 4 4-4" /></svg>
  </button>

  {#if ouvert}
    <div
      class="liste"
      id={`${id}-liste`}
      role="menu"
      aria-label={libelle}
      tabindex="-1"
      popover="manual"
      style:--haut={place && `${place.haut}px`}
      style:--gauche={place && `${place.gauche}px`}
      style:--hauteur={place && `${place.hauteurMax}px`}
      style:--largeur={`${largeur}px`}
      bind:this={liste}
      onkeydown={toucheListe}
    >
      {#each choix as element, i (element.id)}
        <button
          type="button"
          role="menuitem"
          class="choix"
          tabindex="-1"
          aria-disabled={element.desactive === true}
          bind:this={lignes[i]}
          onclick={() => choisir(element)}>{element.libelle}</button
        >
      {/each}
    </div>
  {/if}
</div>

<style>
  .deroulant {
    position: relative;
    display: inline-block;
  }

  /* Le biais et le contour cyan des boutons secondaires (Bouton.svelte), avec une flèche. */
  .declencheur {
    --biais: polygon(10px 0, 100% 0, calc(100% - 10px) 100%, 0 100%);
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-width: 160px;
    height: 38px;
    padding: 0 26px;
    border: 0;
    cursor: pointer;
    clip-path: var(--biais);
    background: var(--cyan);
    color: var(--cyan);
    font: 700 13px var(--police);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .declencheur::before {
    content: '';
    position: absolute;
    inset: 1px;
    clip-path: var(--biais);
    background: var(--panneau);
  }

  .declencheur span,
  .declencheur svg {
    position: relative;
  }

  .declencheur svg {
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }

  .declencheur.petit {
    min-width: 0;
    height: 30px;
    padding: 0 20px;
    font-size: 11.5px;
    letter-spacing: 0.1em;
  }

  .declencheur:focus-visible {
    outline: none;
  }

  .declencheur:focus-visible::before {
    box-shadow: inset 0 0 0 2px var(--ambre);
  }

  .declencheur:hover:not(:disabled, [aria-disabled='true']) {
    filter: brightness(1.15);
  }

  .declencheur:disabled,
  .declencheur[aria-disabled='true'] {
    opacity: 0.5;
    cursor: default;
  }

  /* Un panneau au liseré fin, à coins coupés, posé près du bouton (couche du dessus, placé à l'ouverture). */
  .liste {
    position: fixed;
    inset: auto;
    top: var(--haut, 0);
    left: var(--gauche, 0);
    display: flex;
    flex-direction: column;
    min-width: var(--largeur);
    max-height: var(--hauteur);
    overflow-y: auto;
    margin: 0;
    padding: 6px;
    border: 1px solid var(--cyan);
    background: var(--panneau);
    clip-path: polygon(0 0, calc(100% - 10px) 0, 100% 10px, 100% 100%, 10px 100%, 0 calc(100% - 10px));
  }

  .choix {
    padding: 8px 12px;
    border: 0;
    background: none;
    color: var(--texte);
    font: 14px var(--police);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .choix:hover:not([aria-disabled='true']),
  .choix:focus-visible {
    background: color-mix(in srgb, var(--cyan) 14%, transparent);
    color: var(--cyan);
  }

  /* L'anneau du thème, en dedans : la liste, qui défile, le couperait. */
  .choix:focus-visible {
    outline-offset: -2px;
  }

  .choix[aria-disabled='true'] {
    color: var(--texte-2);
    opacity: 0.6;
    cursor: default;
  }
</style>

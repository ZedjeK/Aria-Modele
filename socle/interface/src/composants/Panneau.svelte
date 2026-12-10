<!--
  Panneau à coins coupés, opaque, au liseré cyan fin. « accentue » : le liseré épais et le titre en cyan marquent le
  panneau sur lequel agit le bouton orange de la page. Un seul par page, aucun sur une page sans bouton orange.
  « etire » : le panneau prend toute la hauteur qui reste (page pleine hauteur), et son dernier élément aussi (la zone
  de texte d'un éditeur).
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    titre: string;
    accentue?: boolean;
    /** Prend toute la hauteur qui reste dans son parent, et la donne à son dernier élément. */
    etire?: boolean;
    children: Snippet;
  }

  let { titre, accentue = false, etire = false, children }: Props = $props();
</script>

<section class="panneau" class:accentue class:etire aria-label={titre}>
  <div class="dedans">
    <h3>{titre}</h3>
    {@render children()}
  </div>
</section>

<style>
  .panneau {
    --coins: polygon(
      var(--coupe) 0,
      100% 0,
      100% calc(100% - var(--coupe)),
      calc(100% - var(--coupe)) 100%,
      0 100%,
      0 var(--coupe)
    );
    position: relative;
    z-index: 1;
    /* Étiré par son parent (une grille), le dedans le suit : pas de bande du liseré sous un contenu plus court. */
    display: flex;
    flex-direction: column;
    padding: 1px;
    clip-path: var(--coins);
    background: color-mix(in srgb, var(--cyan) 45%, transparent);
  }

  .dedans {
    flex: 1;
    padding: 18px 22px;
    clip-path: var(--coins);
    background: var(--panneau);
  }

  h3 {
    margin: 0 0 10px;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--texte-2);
  }

  /* Une hauteur plancher : fenêtre basse, c'est la page qui défile, le panneau ne s'écrase pas. */
  .etire {
    flex: 1;
    min-height: 220px;
  }

  .etire .dedans {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .etire .dedans > :global(:last-child) {
    flex: 1;
    min-height: 0;
  }

  .accentue {
    padding: 2px;
    background: var(--cyan);
  }

  .accentue h3 {
    color: var(--cyan);
  }
</style>

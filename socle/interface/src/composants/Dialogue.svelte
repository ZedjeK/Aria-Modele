<!--
  Une fenêtre de dialogue posée sur la page : voile sombre, cadre à coins coupés au liseré fin, titre en cyan, puis le
  contenu (À savoir, panneaux) et la rangée du bas (ligne d'état, boutons à droite, l'orange en dernier). Un contenu
  plus haut que la fenêtre défile entre les deux : le titre et les boutons restent en vue. La fenêtre
  n'est jamais accentuée : le liseré accentué va au panneau sur lequel agit le bouton orange. Échap la ferme ; deux
  dialogues ouverts (la demande d'une autre appli par-dessus un premier), Échap ne ferme que celui de devant.
  Elle s'ouvre en dialogue modal : la page derrière est inerte, et le focus revient d'où il venait à la fermeture.
-->
<script module lang="ts">
  /** Les dialogues ouverts, celui de devant en dernier. */
  const ouverts: HTMLDialogElement[] = [];
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import { nouvelEchap } from '../echap';
  import { prendreLeFocus, rendreLeFocus } from '../focus';

  interface Props {
    titre: string;
    fermer: () => void;
    children: Snippet;
    pied: Snippet;
  }

  let { titre, fermer, children, pied }: Props = $props();
  /** Propre à chaque dialogue : deux ouverts ensemble s'annoncent chacun par leur titre. */
  const idTitre = $props.id();
  let voile = $state<HTMLDialogElement | null>(null);
  let cadre = $state<HTMLElement | null>(null);

  $effect(() => {
    const dialogue = voile;
    if (!dialogue) return;
    const origine = prendreLeFocus();
    // Modal : le navigateur rend inerte tout ce qui est derrière.
    dialogue.showModal();
    ouverts.push(dialogue);
    // Le cadre, pas le premier bouton : une touche Entrée restée enfoncée ne valide rien.
    cadre?.focus();
    const touche = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || ouverts.at(-1) !== dialogue) return;
      // Le navigateur ne doit pas fermer de lui-même : c'est `fermer` qui décide (une action en cours la retient).
      e.preventDefault();
      // Gardée enfoncée, la touche se répète : elle fermerait ensuite celui de derrière.
      if (nouvelEchap(e)) fermer();
    };
    window.addEventListener('keydown', touche);
    return () => {
      window.removeEventListener('keydown', touche);
      ouverts.splice(ouverts.indexOf(dialogue), 1);
      dialogue.close();
      rendreLeFocus(origine);
    };
  });
</script>

<dialog class="voile" aria-labelledby={idTitre} bind:this={voile}>
  <div class="cadre" tabindex="-1" bind:this={cadre}>
    <div class="dedans">
      <h2 id={idTitre}>{titre}</h2>
      <div class="contenu">{@render children()}</div>
      <div class="pied">{@render pied()}</div>
    </div>
  </div>
</dialog>

<style>
  /* Les styles que le navigateur pose sur un <dialog> sont défaits : le voile couvre toute la fenêtre. */
  .voile {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    border: 0;
    color: inherit;
    /* La colonne tient dans la fenêtre : un contenu trop long ne pousse plus le cadre hors de l'écran. */
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    padding: 24px;
    background: color-mix(in srgb, var(--fond) 72%, transparent);
  }

  .voile[open] {
    display: grid;
  }

  /* Le voile est le dialogue lui-même : le fond du navigateur ne s'y ajoute pas. */
  .voile::backdrop {
    background: transparent;
  }

  .cadre {
    --coins: polygon(
      var(--coupe) 0,
      100% 0,
      100% calc(100% - var(--coupe)),
      calc(100% - var(--coupe)) 100%,
      0 100%,
      0 var(--coupe)
    );
    width: min(620px, 100%);
    max-height: 100%;
    padding: 1px;
    clip-path: var(--coins);
    background: color-mix(in srgb, var(--cyan) 45%, transparent);
    outline: none;
  }

  .dedans {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-height: calc(100vh - 50px);
    /* En dernier recours : une erreur si longue que la rangée du bas ne tient pas à elle seule dans la fenêtre. */
    overflow-y: auto;
    padding: 24px;
    clip-path: var(--coins);
    background: var(--fond);
  }

  /* Il va jusqu'aux bords du cadre, et déborde de 4 px en haut et en bas : le contour de focus de ce qu'il contient
     n'est pas rogné, et sa barre de défilement longe le cadre. */
  .contenu {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin: -4px -24px;
    padding: 4px 24px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--ligne) transparent;
  }

  /* Trop haut, il reçoit le focus pour défiler au clavier. Vers l'intérieur : dehors, le cadre rognerait le contour. */
  .contenu:focus-visible {
    outline-offset: -2px;
  }

  h2 {
    margin: 0;
    color: var(--cyan);
    font-size: 20px;
    font-weight: 600;
  }

  .pied {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
  }
</style>

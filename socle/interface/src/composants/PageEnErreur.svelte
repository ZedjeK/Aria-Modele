<!--
  Ce qui remplace une page dont l'affichage a échoué : ce qui s'est passé, et de quoi la relancer. Le reste de la fenêtre
  marche toujours. Posé par Fenetre, qui note l'erreur au journal.
-->
<script lang="ts">
  import { messageErreur } from '../api';
  import Bouton from './Bouton.svelte';
  import Panneau from './Panneau.svelte';

  interface Props {
    /** Le titre de la page dans le menu. */
    titre: string;
    erreur: unknown;
    recharger: () => void;
  }

  let { titre, erreur, recharger }: Props = $props();
</script>

<div role="alert">
  <Panneau titre="Page arrêtée">
    <p>La page «&nbsp;{titre}&nbsp;» n'a pas pu s'afficher. Le reste de l'appli marche toujours.</p>
    <p class="aide">
      Ce que tu n'avais pas enregistré sur cette page peut être perdu. Si l'erreur revient, «&nbsp;Exporter le
      diagnostic&nbsp;», dans le Journal, aide à la signaler.
    </p>
    <p class="aide code">{messageErreur(erreur)}</p>
    <Bouton onclick={recharger}>Recharger la page</Bouton>
  </Panneau>
</div>

<style>
  p {
    margin: 0 0 10px;
  }

  .aide {
    color: var(--texte-2);
  }
</style>

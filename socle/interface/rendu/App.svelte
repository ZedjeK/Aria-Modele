<!--
  Banc de rendu : une appli d'essai qui montre la fenêtre du socle avec des pages proches d'une vraie appli (un
  panneau accentué, une jauge, une ligne de boutons, des cases). Il ne fait partie d'aucune appli.
-->
<script lang="ts">
  import Fenetre from '../src/Fenetre.svelte';
  import Bouton from '../src/composants/Bouton.svelte';
  import Jauge from '../src/composants/Jauge.svelte';
  import Panneau from '../src/composants/Panneau.svelte';
  import type { Famille } from '../src/fenetre';
  import type { Pastille } from '../src/menu';
  import logo from './logo.svg';

  const familles: Famille[] = [
    {
      titre: 'Travail',
      pages: [
        { id: 'accueil', titre: 'Accueil' },
        { id: 'atelier', titre: 'Atelier', large: true },
      ],
    },
  ];
  const pastilles: Pastille[] = [
    { nom: 'Disque', detail: '41 % libre', ton: 'actif' },
    { nom: 'Moteur', detail: 'en veille', ton: 'repos' },
  ];
</script>

<Fenetre {logo} {familles} {pastilles}>
  {#snippet contenu(page)}
    {#if page === 'accueil'}
      <h1>Accueil</h1>
      <Panneau titre="Exemple d'action" accentue>
        <p>Une phrase assez longue pour se replier dans une fenêtre étroite, comme le font les pages d'une vraie appli.</p>
        <Jauge etiquette="Disque" fraction={0.41} mesure="212 Go libres sur 512 Go" />
        <div class="actions">
          <Bouton genre="discret">Annuler</Bouton>
          <Bouton>Secondaire</Bouton>
          <Bouton genre="principal">Mesurer le disque</Bouton>
        </div>
      </Panneau>
    {:else if page === 'atelier'}
      <h1>Atelier</h1>
      <div class="deux">
        <Panneau titre="Texte"><p>Une page de travail déclarée large.</p></Panneau>
        <Panneau titre="Aperçu"><p>Ses deux panneaux tiennent côte à côte.</p></Panneau>
      </div>
    {/if}
  {/snippet}
</Fenetre>

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 12px;
  }

  .deux {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }
</style>

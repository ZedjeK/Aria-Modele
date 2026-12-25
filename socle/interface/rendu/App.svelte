<!--
  Banc de rendu : une appli d'essai qui montre la fenêtre du socle avec des pages proches d'une vraie appli (un
  panneau accentué, une jauge, une ligne de boutons, un menu déroulant, des cases). Il ne fait partie d'aucune appli.
  Avec « ?menu » dans l'adresse, l'appli remplit aussi le menu latéral (une liste de conversations qui défile) ; avec
  « ?tache », une troisième pastille et une tâche longue au nom long chargent la barre du haut ; avec « ?doublons »,
  deux pastilles portent le même nom, et une famille celui de la famille du socle.
-->
<script lang="ts">
  import { emit } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import Fenetre from '../src/Fenetre.svelte';
  import FichiersRecents from '../src/dialogues/FichiersRecents.svelte';
  import Bouton from '../src/composants/Bouton.svelte';
  import Case from '../src/composants/Case.svelte';
  import Jauge from '../src/composants/Jauge.svelte';
  import MenuDeroulant from '../src/composants/MenuDeroulant.svelte';
  import Panneau from '../src/composants/Panneau.svelte';
  import SousOnglets from '../src/composants/SousOnglets.svelte';
  import TacheEnCours from '../src/composants/TacheEnCours.svelte';
  import ZoneDepot from '../src/composants/ZoneDepot.svelte';
  import type { Famille, Outils, ReglagesAppli } from '../src/fenetre';
  import type { Pastille } from '../src/menu';
  import { taches } from '../src/taches.svelte';
  import { repeterVisible } from '../src/visibilite.svelte';
  import logo from './logo.svg';

  const parametresAdresse = new URLSearchParams(location.search);
  const avecDoublons = parametresAdresse.has('doublons');
  const familles: Famille[] = [
    {
      titre: 'Travail',
      pages: [
        { id: 'accueil', titre: 'Accueil' },
        { id: 'atelier', titre: 'Atelier', large: true },
        { id: 'editeur', titre: 'Éditeur', large: true, pleineHauteur: true, serree: true },
      ],
    },
    ...(avecDoublons ? [{ titre: 'Appli', pages: [{ id: 'service', titre: 'Service' }] }] : []),
  ];
  const avecMenu = parametresAdresse.has('menu');
  const avecTache = parametresAdresse.has('tache');
  const texteEditeur =
    'Une page pleine hauteur : ce panneau prend la place qui reste, et la zone de texte aussi.\n'.repeat(4);
  const conversations = Array.from({ length: 24 }, (_, i) =>
    i % 5 === 0 ? `Conversation ${i + 1} avec un titre assez long pour être coupé` : `Conversation ${i + 1}`,
  );
  let choisie = $state(conversations[0]);
  let recentsOuverts = $state(false);
  let dernierOuvert = $state('');
  // Sept sous-onglets, dont un au nom en deux mots : à 900 × 600, ils ne tiennent pas sur une rangée.
  const onglets = ['Modèles', 'Découvrir', 'Moteurs', 'Linux isolé', 'Agent', 'Extensions', 'Instructions'].map(
    (titre) => ({ id: titre, titre }),
  );
  let onglet = $state('Modèles');
  // Une liste que gestes.mjs change : deux mêmes noms y sont deux mêmes clés, et la page ne peut plus s'afficher.
  const lireNoms = (): string[] => (window.banc.lire('essai_noms') as string[] | undefined) ?? ['Alix', 'Camille'];
  // Six autres dans un volet de 360 px, comme à côté d'une conversation : la variante serrée.
  const ongletsVolet = ['Environnement', 'Plan', 'Modifs', 'Artefact', 'Terminal', 'Arrière-plan'].map((titre) => ({
    id: titre,
    titre,
  }));
  let ongletVolet = $state('Plan');

  const pastilles: Pastille[] = [
    { nom: 'Disque', detail: '41 % libre', ton: 'actif' },
    { nom: 'Moteur', detail: 'en veille', ton: 'repos' },
    ...(avecTache ? [{ nom: 'Modèle', detail: 'chargement', ton: 'actif' } satisfies Pastille] : []),
    ...(avecDoublons ? [{ nom: 'Moteur', detail: 'en marche', ton: 'actif' } satisfies Pastille] : []),
  ];

  // Une lecture qui se répète, posée dans un effet et qui change un état, comme dans une page : verifier.mjs les compte.
  let lectures = $state(0);
  $effect(() =>
    repeterVisible(() => {
      lectures += 1;
      document.body.dataset.lectures = String(lectures);
    }, 200),
  );

  // Une tâche longue en cours, comme le chargement d'un gros modèle : sa pastille s'ajoute aux autres.
  onMount(() => {
    if (!avecTache) return;
    void emit('tache', {
      id: 1,
      libelle: 'Chargement du modèle',
      detail: 'Ternary-Bonsai-2-27B-PQ2_0-instruct.gguf',
      progression: 0.24,
      etape: 'en-cours',
      debut: Date.now(),
      annulable: true,
      lectureSeule: false,
      enGrand: false,
    });
  });
</script>

{#snippet listeMenu(page: string, outils: Outils)}
  {#each conversations as c (c)}
    <button
      type="button"
      class="conversation"
      class:choisie={page === 'accueil' && c === choisie}
      title={c}
      onclick={() => {
        choisie = c;
        outils.ouvrir('accueil');
      }}>{c}</button
    >
  {/each}
{/snippet}

{#snippet reglagesEssai(reglages: ReglagesAppli)}
  <Panneau titre="Réglage de l'appli">
    <label class="ligne-reglage">
      Éléments par page
      <select
        value={String(reglages.lire('parPage') ?? 20)}
        onchange={(e) => reglages.ecrire('parPage', Number(e.currentTarget.value))}
      >
        <option value="10">10</option>
        <option value="20">20</option>
        <option value="50">50</option>
      </select>
    </label>
    <Case
      cochee={reglages.lire('grille') === true}
      onchange={(cochee) => reglages.ecrire('grille', cochee)}
      aide="Visible à l'écran, jamais dans un document exporté."
    >
      Afficher la grille
    </Case>
    <Case cochee={false} desactive>Aimanter à la grille</Case>
  </Panneau>
{/snippet}

<Fenetre {logo} {familles} {pastilles} menu={avecMenu ? listeMenu : undefined} parametres={reglagesEssai}>
  {#snippet contenu(page, outils)}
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
        <div class="actions">
          <MenuDeroulant
            libelle="Exporter"
            choix={[
              { id: 'markdown', libelle: 'Markdown (.md)' },
              { id: 'html', libelle: 'Page web (.html)', desactive: true },
              { id: 'pdf', libelle: 'Document PDF (.pdf)' },
            ]}
            surChoix={(format) => outils.signaler(`Export choisi : ${format}`)}
          />
        </div>
        {#each Object.values(taches) as tache (tache.id)}
          <TacheEnCours {tache} signaler={outils.signaler} />
        {/each}
      </Panneau>
    {:else if page === 'editeur'}
      <ZoneDepot texte="Dépose ton document ici" deposer={() => outils.signaler('Document déposé.')} etire>
        <h1>Éditeur</h1>
        <p class="sous-titre">Une page pleine hauteur, dans une zone où l'on dépose un fichier.</p>
        <Panneau titre="Texte" etire titreCache>
          <textarea class="texte" aria-label="Texte du document">{texteEditeur}</textarea>
        </Panneau>
      </ZoneDepot>
    {:else if page === 'atelier'}
      <h1>Atelier</h1>
      <SousOnglets {onglets} bind:actif={onglet} />
      <div class="deux">
        <Panneau titre="Texte">
          <p>Une page de travail déclarée large.</p>
          <label>Joueurs <input type="number" value="4" /></label>
          <label>Âge <input type="number" placeholder="vide : le MJ la déduit" /></label>
          <label class="colonne">Année <input type="number" placeholder="vide : le MJ la déduit" /></label>
        </Panneau>
        <Panneau titre="Aperçu"><p>Ses deux panneaux tiennent côte à côte.</p></Panneau>
      </div>
      <aside class="volet" aria-label="Volet étroit">
        <SousOnglets onglets={ongletsVolet} bind:actif={ongletVolet} serree />
      </aside>
      <div class="actions">
        <Bouton onclick={() => (recentsOuverts = true)}>Fichiers récents</Bouton>
      </div>
      <ul>
        {#each lireNoms() as nom (nom)}<li>{nom}</li>{/each}
      </ul>
      {#if dernierOuvert}<p>Ouvert : <span class="code">{dernierOuvert}</span></p>{/if}
    {/if}
  {/snippet}
</Fenetre>

{#if recentsOuverts}
  <FichiersRecents ouvrir={(chemin) => (dernierOuvert = chemin)} fermer={() => (recentsOuverts = false)} />
{/if}

<style>
  .texte {
    width: 100%;
    resize: none;
    border: 1px solid var(--ligne);
    background: var(--fond);
    color: var(--texte);
    font: 14px/1.6 var(--police-code);
    padding: 12px;
  }

  .ligne-reglage {
    margin-bottom: 12px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }

  .conversation {
    display: block;
    width: 100%;
    padding: 8px 20px;
    overflow: hidden;
    border: 0;
    border-left: 3px solid transparent;
    background: none;
    color: var(--texte-2);
    font: 13px var(--police);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }

  .conversation.choisie {
    border-left-color: var(--cyan);
    color: var(--cyan);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 12px;
  }

  .volet {
    width: 360px;
    max-width: 100%;
    padding: 10px;
    border: 1px solid var(--ligne);
    background: var(--panneau);
  }

  .colonne {
    display: flex;
    flex-direction: column;
  }

  .deux {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 16px;
  }
</style>

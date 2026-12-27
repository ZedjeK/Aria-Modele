<!--
  Le rangement de ce que l'ancienne version a laissé, posé sur la page (proposé une fois à l'ouverture de la
  fenêtre, puis depuis les Paramètres) : ce qui sera rangé, puis le bilan. Rien n'est supprimé : tout va dans sauvegardes\ancienne-version-<date>\, et se restaure à la main.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { apercuAncienneVersion, messageErreur, rangementsAncienneVersion, rangerAncienneVersion } from '../api';
  import type { ApercuAncienneVersion, RangementAncienneVersion } from '../api';
  import { ligneReste, placeRestes } from '../ancienne';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    /** Le dernier aperçu lu : il se montre tout de suite, puis laisse la place à celui relu à l'ouverture. */
    apercu: ApercuAncienneVersion;
    /** Ferme le dialogue ; `range` dit si quelque chose a été rangé (les Paramètres relisent alors l'aperçu). */
    fermer: (range: boolean) => void;
  }

  let { apercu: dernier, fermer }: Props = $props();
  /** Relu à chaque ouverture : l'ancienne version a pu être fermée, ou lancée, depuis. */
  let apercu = $derived(dernier);
  let enCours = $state(false);
  let bilan = $state<RangementAncienneVersion | null>(null);
  /** Le rangement s'efface depuis les Paramètres ; pas dans une appli élevée en permanence. */
  let effacable = $state(false);
  let etat = $state('');
  let erreur = $state(false);
  const bloque = $derived(apercu.enCours.length > 0 || !apercu.repriseFaite);
  /** Les programmes à fermer, une fois chacun : le cœur donne une ligne par processus. */
  const aFermer = $derived([...new Set(apercu.enCours)]);

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  /** Relit l'aperçu ; faux si la lecture a échoué, et l'erreur se lit ici. */
  async function relire(): Promise<boolean> {
    try {
      apercu = (await apercuAncienneVersion()) ?? apercu;
      return true;
    } catch (e) {
      signaler(messageErreur(e), true);
      return false;
    }
  }

  /** L'ancienne version vient d'être fermée, dialogue ouvert : inutile de le fermer et de le rouvrir. */
  async function verifier() {
    signaler('Vérification…');
    if (await relire()) signaler(bloque ? 'Elle tourne encore.' : 'Elle est fermée : tu peux ranger.');
  }

  onMount(() => void relire());

  async function ranger() {
    enCours = true;
    signaler('Rangement en cours…');
    try {
      const fait = await rangerAncienneVersion();
      bilan = fait;
      if (fait.nonRanges.length > 0) signaler('Rangement incomplet : le détail est ci-dessus.', true);
      else signaler('Rangement fait.');
      effacable = (await rangementsAncienneVersion().catch(() => [])).length > 0;
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      enCours = false;
    }
  }
</script>

<Dialogue titre="Ranger l'ancienne version" fermer={() => !enCours && fermer(bilan !== null)}>
  {#if bilan === null}
    <ASavoir>
      Rien n'est supprimé : tout est déplacé dans <span class="code">sauvegardes\ancienne-version-…</span>, d'où tu
      peux le remettre à la main. Les entrées de démarrage y sont notées avant d'être retirées, ou reprises au nom de
      l'appli.
    </ASavoir>

    {#if apercu.avertissement}
      <p class="alerte">{apercu.avertissement}</p>
    {/if}

    {#if !apercu.repriseFaite}
      <p class="alerte">Les données de l'ancienne version ne sont pas encore reprises : rien ne se range avant.</p>
    {:else if apercu.enCours.length > 0}
      <p class="alerte">L'ancienne version tourne encore. Ferme-la d'abord :</p>
      <div class="a-fermer">
        <ul>
          {#each aFermer as exe (exe)}<li class="code">{exe}</li>{/each}
        </ul>
        <Bouton petit onclick={() => void verifier()}>Vérifier de nouveau</Bouton>
      </div>
    {/if}

    <Panneau titre={`Ce qui sera rangé (${placeRestes(apercu.restes)})`} accentue={!bloque}>
      <ul>
        {#each apercu.restes as reste, i (i)}
          <li class="code">{ligneReste(reste)}</li>
        {/each}
      </ul>
    </Panneau>
  {:else}
    <ASavoir>
      {#if bilan.dossier}
        Tout ce qui a été rangé est dans <span class="code">{bilan.dossier}</span>.
        {#if effacable}
          La place n'est pas encore rendue : quand cette version te convient, efface l'ancienne depuis les Paramètres.
        {/if}
      {:else}
        Il n'y avait plus rien à ranger.
      {/if}
    </ASavoir>

    <Panneau titre="Bilan">
      <ul>
        {#each bilan.ranges as ligne, i (i)}<li class="code">{ligne}</li>{/each}
        {#each bilan.nonRanges as ligne, i (i)}<li class="code ratee">{ligne}</li>{/each}
      </ul>
    </Panneau>
  {/if}

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{etat}</p>
    {#if bilan === null}
      <Bouton genre="discret" desactive={enCours} onclick={() => fermer(false)}>Annuler</Bouton>
      <Bouton genre="principal" desactive={enCours || bloque} onclick={ranger}>Ranger</Bouton>
    {:else}
      <Bouton genre="discret" onclick={() => fermer(true)}>Fermer</Bouton>
    {/if}
  {/snippet}
</Dialogue>

<style>
  ul {
    margin: 0;
    padding-left: 1.2em;
  }

  li + li {
    margin-top: 6px;
  }

  li.ratee {
    color: var(--rouge);
  }

  /* Le bouton garde sa largeur : c'est le chemin qui passe à la ligne. */
  .a-fermer {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
  }

  .alerte {
    margin: 0 0 8px;
    color: var(--orange);
  }

  .code {
    font-family: var(--police-code);
    overflow-wrap: anywhere;
  }

  .etat {
    flex: 1;
    min-height: 1.5em;
    color: var(--texte-2);
  }

  .etat.erreur {
    color: var(--rouge);
  }
</style>

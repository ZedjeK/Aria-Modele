<!--
  L'effacement d'un rangement de l'ancienne version, posé sur la page des Paramètres : ce qui part, la place rendue, et
  le fait que c'est définitif, avant l'accord. Tant qu'un programme tourne depuis ce dossier, rien ne s'efface. Un
  effacement arrêté en route montre ce qui reste, et se reprend ici même.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { effacerAncienneVersion, messageErreur, rangementsAncienneVersion } from '../api';
  import type { RangementConserve } from '../api';
  import { ligneRangement, ligneReste, retrouver } from '../ancienne';
  import { octetsLisibles } from '../jauge';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    rangement: RangementConserve;
    /** Ferme le dialogue ; `change` dit si un effacement a été tenté (les Paramètres relisent alors la liste). */
    fermer: (change: boolean) => void;
  }

  let { rangement: dernier, fermer }: Props = $props();
  /** Relu à chaque ouverture : l'ancienne version a pu être fermée, ou lancée, depuis. */
  let rangement = $derived(dernier);
  let enCours = $state(false);
  let tente = $state(false);
  let efface = $state(false);
  let etat = $state('');
  let erreur = $state(false);
  /** Les programmes à fermer, une fois chacun : le cœur donne une ligne par processus. */
  const aFermer = $derived([...new Set(rangement.enCours)]);

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  /** Relit le rangement ; faux si la lecture a échoué, et l'erreur se lit ici. */
  async function relire(): Promise<boolean> {
    try {
      rangement = retrouver(await rangementsAncienneVersion(), rangement.nom) ?? rangement;
      return true;
    } catch (e) {
      signaler(messageErreur(e), true);
      return false;
    }
  }

  async function verifier() {
    signaler('Vérification…');
    if (await relire()) signaler(aFermer.length > 0 ? 'Elle tourne encore.' : 'Elle est fermée : tu peux effacer.');
  }

  onMount(() => void relire());

  async function effacer() {
    enCours = true;
    tente = true;
    signaler('Effacement en cours…');
    try {
      const place = await effacerAncienneVersion(rangement.nom);
      efface = true;
      signaler(`Effacée : ${octetsLisibles(place)} rendus.`);
    } catch (e) {
      // Arrêté en route, il reste une partie du dossier, sous un autre nom : c'est elle que le bouton reprend.
      await relire();
      signaler(messageErreur(e), true);
    } finally {
      enCours = false;
    }
  }
</script>

<Dialogue titre="Effacer l'ancienne version" fermer={() => !enCours && fermer(tente)}>
  {#if efface}
    <ASavoir>L'ancienne version n'est plus sur ce PC. Tes données et cette version de l'appli n'ont pas changé.</ASavoir>
  {:else}
    <ASavoir>
      C'est définitif : ce dossier ne passe pas par la corbeille, et tu ne pourras plus revenir à l'ancienne version ni à
      ses réglages d'alors. Ce que cette version de l'appli a repris n'est pas touché.
    </ASavoir>

    {#if aFermer.length > 0}
      <p class="alerte">L'ancienne version tourne encore. Ferme-la d'abord :</p>
      <div class="a-fermer">
        <ul>
          {#each aFermer as exe (exe)}<li class="code">{exe}</li>{/each}
        </ul>
        <Bouton petit onclick={() => void verifier()}>Vérifier de nouveau</Bouton>
      </div>
    {/if}

    <Panneau titre={`Ce qui sera effacé (${octetsLisibles(rangement.taille)})`} accentue={aFermer.length === 0}>
      <p class="ou">{ligneRangement(rangement)}, dans <span class="code">{rangement.dossier}</span></p>
      <ul>
        {#each rangement.contenu as reste, i (i)}
          <li class="code">{ligneReste(reste)}</li>
        {/each}
      </ul>
    </Panneau>
  {/if}

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{etat}</p>
    {#if efface}
      <Bouton genre="discret" onclick={() => fermer(true)}>Fermer</Bouton>
    {:else}
      <Bouton genre="discret" desactive={enCours} onclick={() => fermer(tente)}>Annuler</Bouton>
      <Bouton genre="principal" desactive={enCours || aFermer.length > 0} onclick={() => void effacer()}>
        Effacer définitivement
      </Bouton>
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

  .ou {
    margin: 0 0 10px;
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

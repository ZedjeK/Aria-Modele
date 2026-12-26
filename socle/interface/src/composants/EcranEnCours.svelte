<!--
  L'écran « en cours » : tant que tourne une opération que l'utilisateur attend, l'appli s'assombrit derrière une carte
  qui dit ce qui se fait, où ça en est et si le PC est modifié. « Continuer en arrière-plan », ou Échap, rend l'appli
  sans rien arrêter ; « Annuler » n'est là que si l'opération sait s'arrêter. Finie, la carte s'en va ; en échec, elle
  reste avec sa raison jusqu'à « Fermer ».
  Ce n'est pas un dialogue modal du navigateur : la barre de titre reste active, et un vrai dialogue (l'assistant, la
  demande d'une autre appli) passe devant. Fenetre rend inerte ce que la carte couvre.
-->
<script lang="ts">
  import { annulerTache, messageErreur } from '../api';
  import { nouvelEchap } from '../echap';
  import { dureeLisible, ecran } from '../en-cours.svelte';
  import { segmentsRemplis } from '../jauge';
  import { annonceTache } from '../taches.svelte';
  import { repeterVisible, visibilite } from '../visibilite.svelte';
  import Bouton from './Bouton.svelte';

  const SEGMENTS = 24;
  const rangs = Array.from({ length: SEGMENTS }, (_, i) => i);
  const id = $props.id();

  let carte = $state<HTMLElement | null>(null);
  let maintenant = $state(Date.now());
  /** La tâche dont l'annulation est demandée : une autre peut suivre dans la même carte. */
  let demandee = $state<number | null>(null);
  let refus = $state<{ tache: number; message: string } | null>(null);

  const tache = $derived(ecran.montree);
  const echec = $derived(tache?.etape === 'echec');
  const progression = $derived(tache?.progression ?? null);
  const pourcent = $derived(progression === null ? null : Math.round(progression * 100));
  const duree = $derived(dureeLisible(maintenant - (tache?.debut ?? maintenant)));
  const assurance = $derived(
    echec
      ? "L'opération s'est arrêtée avant la fin."
      : tache?.lectureSeule
        ? "Lecture seule : rien n'est modifié sur ton PC."
        : "Garde l'appli ouverte jusqu'à la fin.",
  );

  const dialogueOuvert = () => document.querySelector('dialog[open]') !== null;

  $effect(() => {
    if (!carte) return;
    if (!dialogueOuvert()) carte.focus();
    const arreter = repeterVisible(() => (maintenant = Date.now()), 1000);
    return () => {
      arreter();
      ecran.rendreLeFocus();
    };
  });

  async function annuler(numero: number) {
    demandee = numero;
    refus = null;
    try {
      // Trop tard : l'opération vient de finir, ou de passer le pas où elle ne s'arrête plus.
      if (!(await annulerTache(numero))) demandee = null;
    } catch (e) {
      demandee = null;
      refus = { tache: numero, message: messageErreur(e) };
    }
  }

  /** Tant que la carte est là, le clavier est à elle : la page couverte ne reçoit rien, ses raccourcis compris. */
  function touche(e: KeyboardEvent) {
    if (!tache || dialogueOuvert()) return;
    e.stopPropagation();
    if (e.key !== 'Escape') return;
    e.preventDefault();
    if (nouvelEchap(e)) ecran.quitter();
  }
</script>

<svelte:window onkeydowncapture={touche} />

<p class="annonce" role="status">{ecran.derniere ? annonceTache(ecran.derniere) : ''}</p>

{#if tache}
  <div class="ecran" class:anime={visibilite.visible} class:echec>
    <div
      class="carte"
      role="dialog"
      aria-labelledby={`${id}-titre`}
      aria-describedby={`${id}-assurance`}
      tabindex="-1"
      bind:this={carte}
    >
      <div class="dedans">
        <div class="tete">
          <svg class="roue" viewBox="0 0 46 46" aria-hidden="true">
            <circle cx="23" cy="23" r="19" />
            {#if echec}
              <path d="M16.5 16.5l13 13M29.5 16.5l-13 13" />
            {:else}
              <circle class="arc" cx="23" cy="23" r="19" pathLength="100" />
            {/if}
          </svg>
          <div class="noms">
            <h2 id={`${id}-titre`}>{tache.libelle}</h2>
            <p id={`${id}-assurance`}>{assurance}</p>
          </div>
          {#if !echec}<span class="chiffre">{pourcent === null ? duree : `${pourcent} %`}</span>{/if}
        </div>

        {#if echec}
          <p class="raison">{tache.detail}</p>
        {:else}
          <div
            class="segments"
            class:inconnue={pourcent === null}
            role="progressbar"
            aria-label={tache.libelle}
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={pourcent ?? undefined}
          >
            {#each rangs as rang (rang)}
              <i class:plein={rang < segmentsRemplis(progression, SEGMENTS)} style:--rang={rang}></i>
            {/each}
          </div>
          <p class="detail code">
            <span>{demandee === tache.id ? 'Annulation demandée…' : tache.detail || 'en cours'}</span>
            {#if pourcent !== null}<span class="depuis">· depuis {duree}</span>{/if}
          </p>
          {#if refus?.tache === tache.id}<p class="raison" role="alert">{refus.message}</p>{/if}
        {/if}

        <div class="pied">
          {#if !echec && tache.annulable}
            <Bouton genre="discret" desactive={demandee === tache.id} onclick={() => void annuler(tache.id)}>
              Annuler
            </Bouton>
          {/if}
          <!-- Le même bouton jusqu'au bout : au clavier, le focus y reste quand l'opération échoue. -->
          <Bouton onclick={() => ecran.quitter()}>{echec ? 'Fermer' : 'Continuer en arrière-plan'}</Bouton>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  /* Lue, pas montrée. */
  .annonce {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* La carte se centre sous la barre de titre (44 px), qui passe devant (BarreTitre, « devant »). */
  .ecran {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    padding: 60px 24px 24px;
    background: color-mix(in srgb, var(--fond) 72%, transparent);
    animation: parait 0.2s ease-out;
  }

  /* En douceur : une opération finie juste après ne fait pas un éclair. */
  @keyframes parait {
    from {
      opacity: 0;
    }
  }

  .carte {
    --coins: polygon(
      var(--coupe) 0,
      100% 0,
      100% calc(100% - var(--coupe)),
      calc(100% - var(--coupe)) 100%,
      0 100%,
      0 var(--coupe)
    );
    --accent: var(--cyan);
    width: min(560px, 100%);
    padding: 1px;
    clip-path: var(--coins);
    background: var(--accent);
    outline: none;
  }

  .echec .carte {
    --accent: var(--rouge);
  }

  .dedans {
    padding: 28px;
    clip-path: var(--coins);
    background: var(--panneau);
  }

  .tete {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  .roue {
    flex: none;
    width: 46px;
    height: 46px;
    fill: none;
    stroke: var(--ligne);
    stroke-width: 5;
  }

  .echec .roue {
    stroke: var(--rouge);
    stroke-width: 3;
  }

  .arc {
    stroke: var(--orange);
    stroke-dasharray: 25 75;
    transform-origin: center;
  }

  .anime .arc {
    animation: tourne 1.6s linear infinite;
  }

  @keyframes tourne {
    to {
      transform: rotate(360deg);
    }
  }

  .noms {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  h2 {
    margin: 0;
    color: var(--accent);
    font-size: 20px;
    font-weight: 600;
    line-height: 1.3;
  }

  .noms p,
  .detail {
    margin: 2px 0 0;
    color: var(--texte-2);
    font-size: 13px;
  }

  /* Des chiffres de même largeur : rien ne bouge quand ils changent. */
  .chiffre {
    font-size: 24px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .segments {
    display: flex;
    gap: 3px;
    margin: 22px 0 12px;
  }

  .segments i {
    position: relative;
    flex: 1;
    height: 12px;
    background: var(--ligne);
  }

  .segments i.plein {
    background: var(--cyan);
  }

  /* Durée inconnue : une vague passe d'un segment à l'autre. */
  .inconnue i::after {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--cyan);
    opacity: 0;
  }

  /* Un départ négatif : la vague est déjà en route, aucun segment n'attend son tour allumé. */
  .anime .inconnue i::after {
    animation: vague 2.4s linear calc(var(--rang) * 0.1s - 2.4s) infinite;
  }

  @keyframes vague {
    0% {
      opacity: 1;
    }
    25%,
    100% {
      opacity: 0;
    }
  }

  /* Un détail long se coupe, sans faire sauter la carte d'une ligne à l'autre ni cacher la durée. */
  .detail {
    display: flex;
    gap: 1ch;
    min-height: 1.5em;
    white-space: nowrap;
  }

  .detail span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .depuis {
    flex: none;
  }

  /* Une raison très longue défile : les boutons restent en vue. */
  .raison {
    max-height: 30vh;
    margin: 18px 0 0;
    overflow-y: auto;
    overflow-wrap: anywhere;
    color: var(--texte);
    scrollbar-width: thin;
    scrollbar-color: var(--ligne) transparent;
  }

  .pied {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 22px;
  }
</style>

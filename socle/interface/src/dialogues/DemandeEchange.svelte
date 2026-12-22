<!--
  Module « Échanges entre applis » : une autre appli demande une action. Le dialogue dit qui demande (son nom n'est
  pas prouvé), quoi, avec quelles données ; « Refuser » ou « Accepter ». Sans réponse en une minute, le socle refuse
  de lui-même et le dialogue se ferme. Chaque demande a son dialogue et reçoit une seule réponse. Posé par
  Fenetre.svelte quand le module est activé.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ecouterEchanges, messageErreur, repondreEchange } from '../api';
  import type { DemandeAccord } from '../api';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';

  /** Le temps de voir la demande avant que ses boutons répondent, en millisecondes ; plus long, il ferait attendre. */
  const LECTURE = 600;

  /** Les demandes en attente, la plus ancienne d'abord : une à la fois à l'écran. */
  let demandes = $state<DemandeAccord[]>([]);
  const demande = $derived(demandes[0]);
  /** L'accord qui n'est pas parti, avec sa demande : son erreur ne se lit pas sous la demande suivante. */
  let echec = $state<{ numero: number; message: string } | null>(null);
  /** La demande dont les boutons répondent ; aucune le temps de la voir, ni pendant l'envoi de la réponse. */
  let active = $state<number | null>(null);

  $effect(() => {
    const numero = demande?.numero;
    if (numero === undefined) return;
    const minuterie = setTimeout(() => (active = numero), LECTURE);
    return () => clearTimeout(minuterie);
  });

  async function repondre(accepte: boolean) {
    if (!demande || active !== demande.numero) return;
    const numero = demande.numero;
    active = null;
    echec = null;
    try {
      await repondreEchange(numero, accepte);
    } catch (e) {
      // Un accord se redonne. Un refus, non : sans réponse, le socle refuse de lui-même.
      if (accepte) {
        echec = { numero, message: messageErreur(e) };
        active = numero;
        return;
      }
    }
    demandes = demandes.filter((d) => d.numero !== numero);
  }

  onMount(() => {
    const arrets = [
      ecouterEchanges('echange-a-accepter', (d: DemandeAccord) => {
        demandes = [...demandes, d];
      }),
      // Traitée ailleurs ou refusée faute de réponse à temps : le dialogue se ferme.
      ecouterEchanges('echange-traite', (numero: number) => {
        demandes = demandes.filter((d) => d.numero !== numero);
      }),
    ];
    return () => arrets.forEach((a) => void a.then((f) => f()));
  });
</script>

{#if demande}
  {#key demande.numero}
    <Dialogue titre="Une autre appli demande une action" fermer={() => void repondre(false)}>
      <ASavoir>
        La demande dit venir de <strong>{demande.appelant}</strong> : c'est ce qu'elle annonce, rien ne le prouve.
        Refuse si tu n'attendais pas cette demande.
      </ASavoir>

      <Panneau titre={demande.description} accentue>
        <pre class="code">{demande.details}</pre>
      </Panneau>

      {#snippet pied()}
        <p class="etat" role="status">{echec?.numero === demande.numero ? echec.message : ''}</p>
        <Bouton genre="discret" desactive={active !== demande.numero} onclick={() => repondre(false)}>Refuser</Bouton>
        <Bouton genre="principal" desactive={active !== demande.numero} onclick={() => repondre(true)}>Accepter</Bouton>
      {/snippet}
    </Dialogue>
  {/key}
{/if}

<style>
  pre {
    margin: 0;
    max-height: 240px;
    overflow: auto;
    font-family: var(--police-code);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .etat {
    flex: 1;
    min-height: 1.5em;
    color: var(--rouge);
  }
</style>

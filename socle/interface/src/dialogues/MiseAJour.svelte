<!--
  Le dialogue de mise à jour, posé sur la fenêtre de l'appli : ouvert depuis le bandeau ou le menu de l'icône. Le
  téléchargement y montre sa progression et s'annule, jusqu'au remplacement des fichiers.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ecouter, installerMiseAJour, messageErreur, voirNotes } from '../api';
  import type { Avancement, InfosMiseAJour } from '../api';
  import { octetsLisibles } from '../jauge';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import Dialogue from '../composants/Dialogue.svelte';
  import Panneau from '../composants/Panneau.svelte';
  import TacheEnCours from '../composants/TacheEnCours.svelte';

  interface Props {
    infos: InfosMiseAJour;
    fermer: () => void;
  }

  let { infos, fermer }: Props = $props();
  let enCours = $state(false);
  let etat = $state('');
  let erreur = $state(false);
  /**
   * La tâche du dernier essai. Gardée ici : la liste commune (`taches`) l'oublie quelques secondes après sa fin, quand
   * l'installation peut durer encore. Une appli élevée n'en a pas (`socle_installer_mise_a_jour`).
   */
  let tache = $state.raw<Avancement | null>(null);
  const annulee = $derived(tache?.etape === 'annulee');
  const installe = $derived(enCours && tache?.etape === 'finie');

  onMount(() => {
    const arret = ecouter<Avancement>('tache', (recue) => {
      // Le libellé que lui donne le socle (`libelle`, fenetre/mise_a_jour.rs) : une autre tâche de l'appli s'ignore.
      if (recue.libelle !== `Mise à jour ${infos.version}`) return;
      tache = recue;
      // Une annulation voulue n'est pas une erreur, même quand la réponse de la commande arrive avant cet événement.
      if (recue.etape === 'annulee') erreur = false;
    });
    return () => void arret.then((f) => f());
  });

  function signaler(texte: string, estErreur = false) {
    etat = texte;
    erreur = estErreur;
  }

  async function installer() {
    enCours = true;
    tache = null;
    signaler('Téléchargement et vérification…');
    try {
      await installerMiseAJour();
    } catch (e) {
      signaler(messageErreur(e), !annulee);
      enCours = false;
    }
  }

  async function notes() {
    try {
      await voirNotes();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }
</script>

<Dialogue titre={`Mettre à jour ${infos.nom}`} fermer={() => !enCours && fermer()}>
  <ASavoir>
    La nouvelle version est téléchargée depuis la release GitHub de l'appli, vérifiée (taille et empreinte SHA-256),
    puis installée là où l'appli tourne. La version en cours est gardée dans les sauvegardes, et l'appli se relance.
  </ASavoir>

  <Panneau titre="Nouvelle version" accentue>
    <p><strong class="code">{infos.version}</strong> <span class="discret">(en cours : {infos.actuelle})</span></p>
    <p class="discret">Téléchargement : {octetsLisibles(infos.taille)}</p>
    <div class="lien">
      <Bouton genre="discret" onclick={notes}>Voir les notes de version</Bouton>
    </div>
    {#if enCours && tache}
      <TacheEnCours {tache} {signaler} />
    {/if}
  </Panneau>

  {#snippet pied()}
    <p class="etat" class:erreur role="status">{installe ? "Installation, puis relance de l'appli…" : etat}</p>
    <Bouton genre="discret" desactive={enCours} onclick={fermer}>Plus tard</Bouton>
    <Bouton genre="principal" desactive={enCours} onclick={installer}>Installer la mise à jour</Bouton>
  {/snippet}
</Dialogue>

<style>
  p {
    margin: 0;
  }

  .discret {
    margin-top: 6px;
    color: var(--texte-2);
  }

  .lien {
    margin-top: 12px;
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

<!--
  Les paramètres de l'appli elle-même (démarrage, installation, mises à jour, affichage), à part des réglages de son
  travail. Chaque changement est enregistré tout de suite. Pas de bouton orange ici, donc aucun panneau accentué.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import {
    lireAssociations,
    lireDemarrageAuto,
    lireEchanges,
    lireRaccourcis,
    messageErreur,
    reglerAssociation,
    reglerDemarrageAuto,
    reglerRaccourci,
  } from '../api';
  import type { EtatAssociation, EtatEchanges, EtatRaccourci, Identite, Reglages } from '../api';
  import { combinaisonDe } from '../raccourcis';
  import DialogueDesinstallation from '../dialogues/Desinstallation.svelte';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import CarteChoix from '../composants/CarteChoix.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    identite: Identite;
    reglages: Reglages;
    enregistrer: () => void;
    signaler: (texte: string, erreur?: boolean) => void;
    /** Rouvre l'assistant de premier lancement. */
    ouvrirAssistant: () => void;
  }

  let { identite, reglages = $bindable(), enregistrer, signaler, ouvrirAssistant }: Props = $props();
  let demarrageAuto = $state(false);
  let dialogueDesinstallation = $state(false);
  const avecFichiers = $derived(identite.modules.includes('fichiers'));
  let associations = $state<EtatAssociation[]>([]);

  async function relireAssociations() {
    if (!avecFichiers) return;
    try {
      associations = await lireAssociations();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  let echanges = $state<EtatEchanges | null>(null);

  async function relireEchanges() {
    if (!identite.modules.includes('echanges')) return;
    try {
      echanges = await lireEchanges();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  let raccourcis = $state<EtatRaccourci[]>([]);
  /** Le raccourci qui attend sa nouvelle combinaison. */
  let enCapture = $state<string | null>(null);

  async function relireRaccourcis() {
    if (!identite.modules.includes('raccourcis')) return;
    try {
      raccourcis = await lireRaccourcis();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function changerRaccourci(r: EtatRaccourci, combinaison: string) {
    enCapture = null;
    try {
      const fait = await reglerRaccourci(r.id, combinaison);
      raccourcis = fait.raccourcis;
      reglages = fait.reglages;
      const vu = fait.raccourcis.find((x) => x.id === r.id);
      if (vu?.probleme) signaler(`${r.description} : ${vu.probleme}`, true);
      else signaler(combinaison ? `${r.description} : ${vu?.combinaison ?? combinaison}.` : `${r.description} : coupé.`);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  /** Pendant la capture : Échap annule, une combinaison complète est enregistrée. */
  function capturer(r: EtatRaccourci, evenement: KeyboardEvent) {
    evenement.preventDefault();
    if (evenement.code === 'Escape') {
      enCapture = null;
      return;
    }
    const combinaison = combinaisonDe(evenement);
    if (combinaison) void changerRaccourci(r, combinaison);
  }

  async function changerAssociation(type: EtatAssociation, evenement: Event) {
    const active = (evenement.currentTarget as HTMLInputElement).checked;
    try {
      associations = await reglerAssociation(type.extension, active);
      signaler(active ? `.${type.extension} associé à l'appli.` : `.${type.extension} n'est plus associé à l'appli.`);
    } catch (e) {
      signaler(messageErreur(e), true);
      await relireAssociations();
    }
  }

  async function relireDemarrageAuto() {
    if (!identite.enFond) return;
    try {
      demarrageAuto = await lireDemarrageAuto();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function changerDemarrageAuto() {
    try {
      demarrageAuto = await reglerDemarrageAuto(demarrageAuto);
      signaler(demarrageAuto ? 'Démarrage avec Windows activé.' : 'Démarrage avec Windows désactivé.');
    } catch (e) {
      signaler(messageErreur(e), true);
      await relireDemarrageAuto();
    }
  }

  /** La valeur d'un champ nombre au moment où il prend le focus. */
  let avant = 0;

  function retenir(evenement: Event) {
    avant = (evenement.currentTarget as HTMLInputElement).valueAsNumber;
  }

  /** Un nombre vidé (null pour Svelte) n'est pas envoyé : le champ reprend sa valeur d'avant. */
  function enregistrerNombre(evenement: Event, cle: 'minimum' | 'maximum') {
    const champ = evenement.currentTarget as HTMLInputElement;
    if (Number.isNaN(champ.valueAsNumber)) {
      reglages.fond[cle] = avant;
      return;
    }
    enregistrer();
  }

  onMount(() => {
    void relireDemarrageAuto();
    void relireAssociations();
    void relireRaccourcis();
    void relireEchanges();
    // « Démarrer avec Windows » se change aussi dans Windows et dans le menu de l'icône : relu au retour.
    const auRetour = () => void relireDemarrageAuto();
    window.addEventListener('focus', auRetour);
    return () => window.removeEventListener('focus', auRetour);
  });
</script>

<h1>Paramètres</h1>
<p class="sous-titre">{identite.nom} elle-même : démarrage, installation, mises à jour, affichage, assistant.</p>
<ASavoir>
  {identite.enFond
    ? 'Chaque changement est enregistré tout de suite : dans reglages.json, et dans Windows pour le démarrage.'
    : 'Chaque changement est enregistré tout de suite dans reglages.json, dans le dossier de données.'}
</ASavoir>

{#if identite.enFond}
  <Panneau titre="Démarrage">
    <label class="ligne">
      <input type="checkbox" bind:checked={demarrageAuto} onchange={changerDemarrageAuto} />
      Démarrer avec Windows (dans l'icône de notification, sans ouvrir la fenêtre)
    </label>
  </Panneau>
{/if}

{#if associations.length > 0}
  <Panneau titre="Fichiers associés">
    {#each associations as type (type.extension)}
      <label class="ligne">
        <input type="checkbox" checked={type.associee} onchange={(e) => changerAssociation(type, e)} />
        Ouvrir les fichiers <span class="code">.{type.extension}</span> ({type.description}) avec {identite.nom}
        {#if type.associee}
          <span class="aide">{type.parDefaut ? '— par un double-clic' : '— par « Ouvrir avec »'}</span>
        {/if}
      </label>
    {/each}
    <p class="aide note">
      L'appli s'ajoute à « Ouvrir avec » ; elle ne prend le double-clic que si aucune autre appli ne l'a déjà, et
      Windows te laisse changer ce choix. La désinstallation retire tout.
    </p>
  </Panneau>
{/if}

<Panneau titre="Installation">
  <p class="code discret">{identite.dossier}\programme</p>
  <div class="ligne desinstaller">
    <Bouton onclick={() => (dialogueDesinstallation = true)}>Désinstaller</Bouton>
    <span class="aide">
      Retire {identite.enFond ? 'le démarrage avec Windows, ' : ''}{avecFichiers ? 'les fichiers associés, ' : ''}le
      raccourci du Bureau et le programme installé. Tes données restent, sauf si tu demandes de les supprimer.
    </span>
  </div>
</Panneau>

{#if identite.modules.includes('notifications')}
  <Panneau titre="Notifications">
    <label class="ligne">
      <input type="checkbox" bind:checked={reglages.notifications} onchange={enregistrer} />
      Montrer une notification de Windows quand quelque chose demande ton attention et que la fenêtre n'est pas devant
    </label>
  </Panneau>
{/if}

{#if raccourcis.length > 0}
  <Panneau titre="Raccourcis clavier">
    {#each raccourcis as r (r.id)}
      <div class="ligne raccourci">
        <span class="nom">{r.description}</span>
        {#if enCapture === r.id}
          <!-- svelte-ignore a11y_autofocus -->
          <input
            class="capture"
            readonly
            autofocus
            value="Appuie sur la combinaison (Échap : annuler)"
            onkeydown={(e) => capturer(r, e)}
            onblur={() => (enCapture = null)}
          />
        {:else}
          <span class="code" class:coupe={!r.combinaison}>{r.combinaison || 'coupé'}</span>
          <Bouton onclick={() => (enCapture = r.id)}>Changer</Bouton>
          {#if r.combinaison}
            <Bouton genre="discret" onclick={() => changerRaccourci(r, '')}>Couper</Bouton>
          {:else if r.parDefaut}
            <Bouton genre="discret" onclick={() => changerRaccourci(r, r.parDefaut)}>Remettre {r.parDefaut}</Bouton>
          {/if}
        {/if}
        {#if r.probleme}<span class="probleme">{r.probleme}</span>{/if}
      </div>
    {/each}
    <p class="aide note">
      Ils marchent même fenêtre cachée. Un raccourci déjà pris par un autre programme n'est jamais forcé : choisis-en
      un autre.
    </p>
  </Panneau>
{/if}

{#if echanges && echanges.proposes.length > 0}
  <Panneau titre="Échanges entre applis">
    <p class="aide">
      {echanges.adresse
        ? `Les autres applis Aria peuvent appeler ${identite.nom} sur ${echanges.adresse}, avec le jeton de ce lancement.`
        : "Le service d'échanges ne tourne pas : le Journal dit pourquoi."}
    </p>
    <ul class="liste">
      {#each echanges.proposes as [nom, description, genre] (nom)}
        <li>
          {description}
          <span class="aide">— {genre === 'action' ? 'demande ton accord à chaque fois' : 'lecture seule'}</span>
        </li>
      {/each}
    </ul>
  </Panneau>
{/if}

<Panneau titre="Mises à jour">
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.chercherMisesAJour} onchange={enregistrer} />
    Chercher une nouvelle version au lancement (une requête vers GitHub ; rien n'est installé sans ton accord)
  </label>
</Panneau>

<Panneau titre="Fond animé">
  <label class="ligne">
    <input type="checkbox" bind:checked={reglages.fond.actif} onchange={enregistrer} />
    Afficher le fond animé (jamais si Windows demande moins d'animations)
  </label>

  <p class="etiquette">Vitesse</p>
  <div class="cartes">
    <CarteChoix groupe="vitesse" valeur="lente" titre="Lente" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 14 s
    </CarteChoix>
    <CarteChoix groupe="vitesse" valeur="normale" titre="Normale" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 7 s
    </CarteChoix>
    <CarteChoix groupe="vitesse" valeur="rapide" titre="Rapide" bind:choisie={reglages.fond.vitesse} onchange={enregistrer}>
      Un passage toutes les 3,5 s
    </CarteChoix>
  </div>

  <p class="etiquette">Éléments par passage</p>
  <div class="ligne">
    <label>
      Au moins
      <input
        type="number"
        min="1"
        max="12"
        bind:value={reglages.fond.minimum}
        onfocus={retenir}
        onchange={(e) => enregistrerNombre(e, 'minimum')}
      />
    </label>
    <label>
      au plus
      <input
        type="number"
        min="1"
        max="12"
        bind:value={reglages.fond.maximum}
        onfocus={retenir}
        onchange={(e) => enregistrerNombre(e, 'maximum')}
      />
    </label>
  </div>
</Panneau>

<Panneau titre="Assistant">
  <div class="ligne">
    <Bouton onclick={ouvrirAssistant}>Revoir l'assistant</Bouton>
    <span class="aide">Les premiers pas avec l'appli, et ses réglages essentiels.</span>
  </div>
</Panneau>

{#if dialogueDesinstallation}
  <DialogueDesinstallation
    nom={identite.nom}
    donnees={identite.dossier}
    enFond={identite.enFond}
    associations={avecFichiers}
    notifications={identite.modules.includes('notifications')}
    fermer={() => {
      dialogueDesinstallation = false;
      // La désinstallation a pu retirer le démarrage avec Windows : la case suit.
      void relireDemarrageAuto();
      void relireAssociations();
    }}
  />
{/if}

<style>
  .ligne {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
  }

  .desinstaller {
    margin-top: 14px;
  }

  .aide {
    color: var(--texte-2);
  }

  .note {
    margin: 10px 0 0;
  }

  .raccourci + .raccourci {
    margin-top: 8px;
  }

  .raccourci .nom {
    min-width: 220px;
  }

  .coupe {
    color: var(--texte-2);
  }

  .capture {
    min-width: 320px;
    border: 1px solid var(--cyan);
    background: var(--panneau);
    color: var(--cyan);
    padding: 4px 8px;
  }

  .probleme {
    color: var(--rouge);
  }

  .liste {
    margin: 8px 0 0;
    padding-left: 1.2em;
  }

  .code {
    font-family: var(--police-code);
  }

  .etiquette {
    margin: 18px 0 8px;
    color: var(--texte-2);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .cartes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  input[type='number'] {
    width: 4.5em;
  }
</style>

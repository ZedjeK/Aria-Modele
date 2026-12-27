<!--
  Les paramètres de l'appli elle-même (démarrage, installation, mises à jour, affichage), à part des réglages de son
  travail. Chaque changement est enregistré tout de suite. Pas de bouton orange ici, donc aucun panneau accentué.
-->
<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import {
    chercherMiseAJour,
    apercuAncienneVersion,
    lireAssociations,
    lireEchanges,
    lireRaccourcis,
    lireRecents,
    messageErreur,
    ouvrirDonnees,
    rangementsAncienneVersion,
    reglerAssociation,
    reglerRaccourci,
    viderRecents,
  } from '../api';
  import type {
    ApercuAncienneVersion,
    EtatAssociation,
    EtatEchanges,
    EtatRaccourci,
    FichierRecent,
    ListeRecents,
    Identite,
    RangementConserve,
    Reglages,
  } from '../api';
  import { ligneRangement, placeRestes } from '../ancienne';
  import { demarrage, reglerDemarrage, relireDemarrage } from '../demarrage.svelte';
  import { texteRecherche } from '../fenetre';
  import { combinaisonDe, refusAppui } from '../raccourcis';
  import { nombresProposes } from '../recents';
  import DialogueDesinstallation from '../dialogues/Desinstallation.svelte';
  import DialogueEffacerAncienne from '../dialogues/EffacerAncienne.svelte';
  import DialogueRangerAncienne from '../dialogues/RangerAncienne.svelte';
  import ASavoir from '../composants/ASavoir.svelte';
  import Bouton from '../composants/Bouton.svelte';
  import CarteChoix from '../composants/CarteChoix.svelte';
  import Case from '../composants/Case.svelte';
  import Panneau from '../composants/Panneau.svelte';

  interface Props {
    identite: Identite;
    reglages: Reglages;
    enregistrer: () => void;
    signaler: (texte: string, erreur?: boolean) => void;
    /** Rouvre l'assistant de premier lancement. */
    ouvrirAssistant: () => void;
    /** Les panneaux de réglages propres à l'appli, posés avant « Assistant ». */
    appli?: Snippet | undefined;
  }

  let { identite, reglages = $bindable(), enregistrer, signaler, ouvrirAssistant, appli }: Props = $props();
  let enRecherche = $state(false);
  let retourRecherche = $state('Une seule requête vers GitHub, seulement quand tu cliques ; rien n’est installé sans ton accord.');

  async function verifierMaintenant() {
    enRecherche = true;
    // L'erreur d'un essai précédent ne reste pas à côté du résultat de celui-ci.
    signaler('');
    retourRecherche = 'Recherche en cours…';
    try {
      const trouvee = await chercherMiseAJour();
      retourRecherche = trouvee
        ? `La version ${trouvee.version} est publiée (en cours : ${trouvee.actuelle}).`
        : `${identite.version} est à jour.`;
    } catch (e) {
      retourRecherche = messageErreur(e);
      signaler(messageErreur(e), true);
    } finally {
      enRecherche = false;
    }
  }

  async function montrerDonnees() {
    // L'erreur d'un essai précédent ne reste pas après une ouverture réussie.
    signaler('');
    try {
      await ouvrirDonnees();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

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

  /** Les fichiers récents ; null si l'appli n'en garde pas (Appli::fichiers_recents). */
  let recents = $state.raw<FichierRecent[] | null>(null);
  /** Les dossiers récents ; null si l'appli n'en garde pas (Appli::dossiers_recents). */
  let dossiersRecents = $state.raw<FichierRecent[] | null>(null);

  async function relireRecents() {
    if (!avecFichiers) return;
    try {
      [recents, dossiersRecents] = await Promise.all([lireRecents(), lireRecents('dossiers')]);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  function changerNombreRecents(e: Event & { currentTarget: HTMLSelectElement }) {
    reglages.fichiersRecents = Number(e.currentTarget.value);
    enregistrer();
  }

  async function vider(liste: ListeRecents) {
    try {
      await viderRecents(liste);
      if (liste === 'dossiers') dossiersRecents = [];
      else recents = [];
      signaler(`Liste des ${liste} récents vidée.`);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  /** Ce qui reste de l'ancienne version ; rien si l'appli n'en déclare pas. */
  let ancienne = $state<ApercuAncienneVersion | null>(null);
  let dialogueAncienne = $state(false);
  /** Ce qui en est déjà rangé dans les sauvegardes, et que l'utilisateur peut effacer. */
  let rangements = $state.raw<RangementConserve[]>([]);
  let aEffacer = $state.raw<RangementConserve | null>(null);

  async function relireAncienne() {
    try {
      ancienne = await apercuAncienneVersion();
      rangements = await rangementsAncienneVersion();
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

  /** Le raccourci garde sa combinaison, et le refus d'un appui s'efface. */
  function annulerCapture() {
    enCapture = null;
    signaler('');
  }

  /** Pendant la capture : Échap annule, une combinaison complète est enregistrée, un appui refusé dit pourquoi. */
  function capturer(r: EtatRaccourci, evenement: KeyboardEvent) {
    evenement.preventDefault();
    if (evenement.code === 'Escape') {
      annulerCapture();
      return;
    }
    const combinaison = combinaisonDe(evenement);
    const refus = refusAppui(evenement);
    if (combinaison) void changerRaccourci(r, combinaison);
    else if (refus) signaler(refus, true);
  }

  async function changerAssociation(type: EtatAssociation, active: boolean) {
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
      await relireDemarrage();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function changerDemarrageAuto() {
    const { texte, erreur } = await reglerDemarrage();
    signaler(texte, erreur);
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
    void relireAncienne();
    void relireRecents();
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
    <Case bind:cochee={demarrage.actif} onchange={changerDemarrageAuto}>
      Démarrer avec Windows (dans l'icône de notification, sans ouvrir la fenêtre)
    </Case>
  </Panneau>
{/if}

{#if associations.length > 0}
  <Panneau titre="Fichiers associés">
    {#each associations as type, i (i)}
      <Case cochee={type.associee} onchange={(active) => void changerAssociation(type, active)}>
        Ouvrir les fichiers <span class="code">.{type.extension}</span> ({type.description}) avec {identite.nom}
        {#if type.associee}
          <span class="aide">{type.parDefaut ? '— par un double-clic' : '— par «\u00a0Ouvrir avec\u00a0»'}</span>
        {/if}
      </Case>
    {/each}
    <p class="aide note">
      L'appli s'ajoute à «&nbsp;Ouvrir avec&nbsp;» ; elle ne prend le double-clic que si aucune autre appli ne l'a déjà,
      et Windows te laisse changer ce choix. La désinstallation retire tout.
    </p>
  </Panneau>
{/if}

{#if recents !== null}
  <Panneau titre="Fichiers récents">
    <label class="ligne">
      Fichiers gardés dans la liste
      <select value={String(reglages.fichiersRecents)} onchange={changerNombreRecents}>
        {#each nombresProposes(reglages.fichiersRecents) as nombre (nombre)}
          <option value={String(nombre)}>{nombre}</option>
        {/each}
      </select>
    </label>
    <div class="ligne">
      <Bouton genre="discret" desactive={recents.length === 0} onclick={() => void vider('fichiers')}>
        Vider la liste
      </Bouton>
      <span class="aide">
        {Math.min(recents.length, reglages.fichiersRecents)} fichier(s) dans la liste. La vider ne touche pas aux fichiers
        eux-mêmes.
      </span>
    </div>
  </Panneau>
{/if}

{#if dossiersRecents !== null}
  <Panneau titre="Dossiers récents">
    <div class="ligne">
      <Bouton genre="discret" desactive={dossiersRecents.length === 0} onclick={() => void vider('dossiers')}>
        Vider la liste
      </Bouton>
      <span class="aide">
        {dossiersRecents.length} dossier(s) dans la liste. La vider ne touche pas aux dossiers eux-mêmes.
      </span>
    </div>
  </Panneau>
{/if}

<Panneau titre="Installation">
  <p class="code discret">{identite.programme}</p>
  <div class="ligne">
    <Bouton onclick={() => void montrerDonnees()}>Ouvrir le dossier des données</Bouton>
    <span class="aide code">{identite.dossier}</span>
  </div>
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
    <Case bind:cochee={reglages.notifications} onchange={enregistrer}>
      Montrer une notification de Windows quand quelque chose demande ton attention et que la fenêtre n'est pas devant
    </Case>
  </Panneau>
{/if}

{#if raccourcis.length > 0}
  <Panneau titre="Raccourcis clavier">
    <div class="raccourcis">
      {#each raccourcis as r (r.id)}
        <div class="raccourci">
          <span class="nom">{r.description}</span>
          {#if enCapture === r.id}
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="capture"
              readonly
              spellcheck="false"
              autofocus
              value="Appuie sur la combinaison (Échap : annuler)"
              onkeydown={(e) => capturer(r, e)}
              onblur={annulerCapture}
            />
          {:else}
            <span class="code" class:coupe={!r.combinaison}>{r.combinaison || 'coupé'}</span>
            <Bouton petit onclick={() => (enCapture = r.id)}>Changer</Bouton>
            {#if r.combinaison}
              <Bouton genre="discret" petit onclick={() => changerRaccourci(r, '')}>Couper</Bouton>
            {:else if r.parDefaut}
              <Bouton genre="discret" petit onclick={() => changerRaccourci(r, r.parDefaut)}>Remettre {r.parDefaut}</Bouton>
            {/if}
          {/if}
          {#if r.probleme}<span class="probleme">{r.probleme}</span>{/if}
        </div>
      {/each}
    </div>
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
      {#each echanges.proposes as [, description, genre], i (i)}
        <li>
          {description}
          <span class="aide">— {genre === 'action' ? 'demande ton accord à chaque fois' : 'lecture seule'}</span>
        </li>
      {/each}
    </ul>
  </Panneau>
{/if}

<Panneau titre="Mises à jour">
  <Case bind:cochee={reglages.chercherMisesAJour} onchange={enregistrer}>
    {texteRecherche(identite.enFond)}
  </Case>
  <div class="ligne sous-case">
    <Bouton petit desactive={enRecherche} onclick={() => void verifierMaintenant()}>Vérifier maintenant</Bouton>
    <span class="aide" role="status">{retourRecherche}</span>
  </div>
</Panneau>

<Panneau titre="Fond animé">
  <Case bind:cochee={reglages.fond.actif} onchange={enregistrer}>
    Afficher le fond animé (une image fixe si Windows demande moins d'animations)
  </Case>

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

{#if (ancienne && ancienne.restes.length > 0) || rangements.length > 0}
  <Panneau titre="Ancienne version">
    {#if ancienne && ancienne.restes.length > 0}
      <div class="ligne desinstaller">
        <Bouton onclick={() => (dialogueAncienne = true)}>Ranger l'ancienne version</Bouton>
        <span class="aide">
          {ancienne.restes.length} élément(s) laissé(s) par l'ancienne version ({placeRestes(ancienne.restes)}). Ils
          sont déplacés dans les sauvegardes, rien n'est supprimé.
        </span>
      </div>
    {/if}
    {#each rangements as rangement (rangement.nom)}
      <div class="ligne desinstaller">
        <Bouton onclick={() => (aEffacer = rangement)}>Effacer l'ancienne version</Bouton>
        <span class="aide">
          {ligneRangement(rangement)}. L'effacer rend cette place, mais tu ne pourras plus y revenir.
        </span>
      </div>
    {/each}
  </Panneau>
{/if}

{#if appli}{@render appli()}{/if}

<Panneau titre="Assistant">
  <div class="ligne">
    <Bouton onclick={ouvrirAssistant}>Revoir l'assistant</Bouton>
    <span class="aide">Les premiers pas avec l'appli, et ses réglages essentiels.</span>
  </div>
</Panneau>

{#if dialogueAncienne && ancienne}
  <DialogueRangerAncienne
    apercu={ancienne}
    fermer={(range) => {
      dialogueAncienne = false;
      if (range) {
        void relireAncienne();
        // Le rangement a pu passer le démarrage avec Windows au nom de l'appli : la case suit.
        void relireDemarrageAuto();
      }
    }}
  />
{/if}

{#if aEffacer}
  <DialogueEffacerAncienne
    rangement={aEffacer}
    fermer={(change) => {
      aEffacer = null;
      if (change) void relireAncienne();
    }}
  />
{/if}

{#if dialogueDesinstallation}
  <DialogueDesinstallation
    nom={identite.nom}
    donnees={identite.dossier}
    contenu={identite.contenu}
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

  /* Le texte d'un bouton ou d'une ligne reste à côté de lui tant qu'il a la place d'une phrase courte. */
  .ligne > .aide {
    flex: 1 1 16em;
  }

  .sous-case {
    margin-top: 12px;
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

  /* Une seule grille pour tous les raccourcis : nom, combinaison, puis les boutons, alignés d'une ligne à l'autre. */
  .raccourcis {
    display: grid;
    grid-template-columns: minmax(10em, 1fr) auto auto auto;
    align-items: center;
    gap: 10px 16px;
  }

  .raccourci {
    display: contents;
  }

  /* Chaque raccourci commence une ligne de la grille, même si la précédente a un bouton de moins. */
  .raccourci .nom {
    grid-column: 1;
  }

  .raccourci .probleme {
    grid-column: 1 / -1;
  }

  .coupe {
    color: var(--texte-2);
  }

  .capture {
    grid-column: 2 / -1;
    min-width: 0;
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

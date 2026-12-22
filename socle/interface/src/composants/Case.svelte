<!--
  Une case à cocher et son libellé : le texte se replie à côté de la case, jamais dessous. L'aide, facultative, vient
  sous le libellé, et un lecteur d'écran la dit après lui. Une seule forme pour les Paramètres, l'installation et
  les réglages d'une appli.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /**
     * Cochée ou non : `bind:cochee`, et la case suit la valeur, un refus compris. Sans lien, elle n'y revient que si
     * `onchange` fait relire l'objet entier, comme une liste redemandée au cœur.
     */
    cochee: boolean;
    /** Grisée : elle ne répond plus. */
    desactive?: boolean;
    /** Une phrase sous le libellé. */
    aide?: string | undefined;
    /** Après un geste, avec le nouvel état. */
    onchange?: ((cochee: boolean) => void) | undefined;
    /** Le libellé. */
    children: Snippet;
  }

  let { cochee = $bindable(), desactive = false, aide, onchange, children }: Props = $props();
  const id = $props.id();
</script>

<!-- Avec une aide, le libellé nomme seul la case : l'aide la décrit, elle ne se lit pas deux fois. -->
<label class="case-aria" class:desactive>
  <input
    type="checkbox"
    bind:checked={cochee}
    disabled={desactive}
    aria-labelledby={aide ? `${id}-libelle` : undefined}
    aria-describedby={aide ? `${id}-aide` : undefined}
    onchange={(e) => onchange?.(e.currentTarget.checked)}
  />
  <span>
    <span id={`${id}-libelle`}>{@render children()}</span>
    {#if aide}<span class="aide" id={`${id}-aide`}>{aide}</span>{/if}
  </span>
</label>

<style>
  .case-aria {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }

  input {
    flex: none;
    margin-top: 0.2em;
  }

  /* Deux cases qui se suivent. Le nom propre au socle laisse aux applis leur classe « case ». */
  :global(.case-aria) + .case-aria {
    margin-top: 8px;
  }

  .desactive,
  .aide {
    color: var(--texte-2);
  }

  .aide {
    display: block;
  }
</style>

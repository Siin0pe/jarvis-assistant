<script lang="ts">
  // What is known of a server before it is added.
  import { texts } from "../../texts";

  let {
    url,
    foundIn = null,
    account,
    scopes = null,
  }: {
    url: string;
    /** Where a search found the address; `null` when the user gave it. */
    foundIn?: string | null;
    account: string;
    scopes?: string | null;
  } = $props();

  const dialog = texts.connections.dialog;
</script>

<dl>
  <dt>{texts.connections.address}</dt>
  <dd>{url}</dd>
  {#if foundIn !== null}
    <dt>{dialog.foundIn}</dt>
    <dd>{foundIn}</dd>
  {/if}
  <dt>{dialog.signIn}</dt>
  <dd>{account}</dd>
  {#if scopes !== null}
    <dt>{dialog.scopes}</dt>
    <dd>{scopes}</dd>
  {/if}
</dl>

<style>
  dl,
  dd {
    margin: 0;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-8) var(--space-16);
    font-size: var(--text-small);
  }

  dt {
    color: var(--color-text-muted);
  }

  dd {
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }
</style>

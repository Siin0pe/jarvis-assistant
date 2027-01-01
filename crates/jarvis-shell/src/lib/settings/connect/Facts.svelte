<script lang="ts">
  // What is known of a server before it is added.
  import { texts } from "../../texts";
  import Row from "../../ui/Row.svelte";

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

{#snippet fact(label: string, value: string)}
  {#snippet shown()}<span class="value">{value}</span>{/snippet}
  <Row as="li" title={label} actions={shown} />
{/snippet}

<ul class="text-caption">
  {@render fact(texts.connections.address, url)}
  {#if foundIn !== null}
    {@render fact(dialog.foundIn, foundIn)}
  {/if}
  {@render fact(dialog.signIn, account)}
  {#if scopes !== null}
    {@render fact(dialog.scopes, scopes)}
  {/if}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  ul > :global(.row) {
    padding-block: var(--space-8);
    font-size: inherit;
    color: var(--color-text-muted);
  }

  .value {
    min-width: 0;
    color: var(--color-text-soft);
    text-align: right;
    overflow-wrap: anywhere;
  }
</style>

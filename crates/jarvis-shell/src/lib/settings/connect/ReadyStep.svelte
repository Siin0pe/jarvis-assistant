<script lang="ts">
  // The last step: the service is connected. A known service gives a request
  // to try; a server added by its address only finishes.
  import type { CatalogueId } from "../../protocol/CatalogueId";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import AlertBox from "./AlertBox.svelte";

  let {
    service,
    name,
    working,
    problem,
    ontry,
    onfinish,
  }: {
    /** The catalogue's entry at this address, `null` for any other server. */
    service: CatalogueId | null;
    name: string;
    /** The example is on its way to Jarvis. */
    working: boolean;
    /** Why Jarvis did not take the example. */
    problem: string | null;
    ontry: (example: string) => void;
    onfinish: () => void;
  } = $props();
  const id = $props.id();

  const dialog = texts.connections.dialog;
  const example = $derived(service === null ? null : dialog.examples[service]);
</script>

<p class="ready" role="status">{dialog.ready}</p>
<div {id}>
  {#if example !== null}
    <p class="note">{dialog.forExample}</p>
    <p class="example">{dialog.quoted(example)}</p>
  {:else}
    <p class="note">{dialog.askAnything(name)}</p>
  {/if}
</div>
{#if problem !== null}
  <AlertBox title={problem} />
{/if}
<Actions>
  {#if example !== null}
    <Button variant="primary" aria-describedby={id} aria-disabled={working} onclick={() => ontry(example)}>
      {dialog.try}
    </Button>
    <Button onclick={onfinish}>{dialog.finish}</Button>
  {:else}
    <Button variant="primary" aria-describedby={id} onclick={onfinish}>{dialog.finish}</Button>
  {/if}
</Actions>
<p class="later">{dialog.rightsLater}</p>

<style>
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .ready {
    font-size: var(--text-answer);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
    color: var(--color-success);
  }

  .note {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .example {
    margin-top: var(--space-8);
    padding: var(--space-14) var(--space-16);
    background: var(--color-accent-fill);
    font-size: var(--text-heading);
    line-height: var(--leading-list);
  }

  .later {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>

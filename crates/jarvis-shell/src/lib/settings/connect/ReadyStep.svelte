<script lang="ts">
  // The last step: the service is connected. A known service gives a request
  // to try; a server added by its address only finishes.
  import type { Localized } from "../../protocol/Localized";
  import { language } from "../../language.svelte";
  import { localized } from "../../localized";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Actions from "./Actions.svelte";
  import Message from "../../ui/Message.svelte";

  let {
    example: entryExample,
    name,
    ontry,
    onfinish,
  }: {
    /** The request the catalogue entry offers, `null` for any other server. */
    example: Localized | null;
    name: string;
    /** Sends the example; why Jarvis did not take it, else `null`. */
    ontry: (example: string) => Promise<Sentence | null>;
    onfinish: () => void;
  } = $props();
  const id = $props.id();

  const dialog = texts.connections.dialog;
  const example = $derived(
    entryExample === null ? null : localized(entryExample, language()),
  );

  /** The example is on its way to Jarvis. */
  let working = $state(false);
  let problem = $state<Sentence | null>(null);

  async function send(request: string): Promise<void> {
    if (working) return;
    working = true;
    problem = null;
    problem = await ontry(request);
    working = false;
  }
</script>

<p class="ready" role="status" id="{id}-ready">{dialog.ready}</p>
<div {id}>
  {#if example !== null}
    <p class="note">{dialog.forExample}</p>
    <p class="example">{dialog.quoted(example)}</p>
  {:else}
    <p class="note">{dialog.askAnything(name)}</p>
  {/if}
</div>
{#if problem !== null}
  <Message boxed tone="error" role="alert">{problem()}</Message>
{/if}
<Actions>
  {#if example !== null}
    <Button variant="primary" aria-describedby="{id}-ready {id}" aria-disabled={working} onclick={() => void send(example)}>
      {dialog.try}
    </Button>
    <Button onclick={onfinish}>{dialog.finish}</Button>
  {:else}
    <Button variant="primary" aria-describedby="{id}-ready {id}" onclick={onfinish}>{dialog.finish}</Button>
  {/if}
</Actions>
<p class="later">{dialog.rightsLater}</p>

<style>
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .ready {
    font-size: var(--text-title);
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
    padding: var(--space-12) var(--space-16);
    background: var(--color-accent-fill);
    font-size: var(--text-heading);
    line-height: var(--leading-list);
  }

  .later {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>

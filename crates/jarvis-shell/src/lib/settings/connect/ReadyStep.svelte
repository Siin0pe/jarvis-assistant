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
  import { reveal } from "./reveal";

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

<Message boxed tone="ok" id="{id}-ready"><span role="status">{dialog.ready}</span></Message>
<div {id}>
  {#if example !== null}
    <p class="note text-caption">{dialog.forExample}</p>
    <p class="example text-section weight-regular leading-list">{dialog.quoted(example)}</p>
  {:else}
    <p class="note text-caption">{dialog.askAnything(name)}</p>
  {/if}
</div>
{#if problem !== null}
  <div use:reveal={problem}><Message boxed tone="error" role="alert">{problem()}</Message></div>
{/if}
<p class="later text-caption">{dialog.rightsLater}</p>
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

<style>
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .note {
    color: var(--color-text-soft);
  }

  .example {
    margin-top: var(--space-8);
    padding: var(--space-8) var(--space-12);
    background: var(--color-accent-fill);
  }

  .later {
    color: var(--color-text-muted);
  }
</style>

<script lang="ts">
  // « Agrandir », in the full screen's footer once the answer has text: it
  // opens the whole answer in a large panel (`AnswerPanel`), which shows
  // the turn's text as it goes on.
  import type { TurnView } from "../../stores/hud";
  import { texts } from "../../texts";
  import AnswerPanel from "./AnswerPanel.svelte";
  import { requestOf } from "./request";

  let { turn }: { turn: TurnView | null } = $props();

  let open = $state(false);
  const shown = $derived(turn !== null && turn.text.trim() !== "" ? turn : null);
</script>

{#if shown !== null}
  <button type="button" class="expand" aria-haspopup="dialog" onclick={() => (open = true)}>
    {texts.answer.expand}
  </button>
  {#if open}
    <AnswerPanel request={requestOf(shown.input)} text={shown.text} onclose={() => (open = false)} />
  {/if}
{:else}
  <span></span>
{/if}

<style>
  /* As the footer's « Écrire »: a quiet word, not a framed button. */
  .expand {
    justify-self: end;
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    border: 0;
    background: none;
    color: var(--color-text-muted);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-button);
    cursor: pointer;
  }

  .expand:hover {
    color: var(--color-text);
  }

  .expand:focus-visible {
    outline: var(--focus-ring);
  }
</style>

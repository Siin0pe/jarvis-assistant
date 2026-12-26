<script lang="ts">
  // One action's receipt (ADR-0132): a tick only when it was done, a cross
  // and how it ended otherwise. The mark is drawn for the eye; a screen
  // reader hears the words, which say the same.
  import { texts } from "../texts";
  import type { ActionOutcome } from "../texts";

  let { text, outcome }: { text: string; outcome: ActionOutcome } = $props();

  const done = $derived(outcome === "done" || outcome === "agreed");
</script>

<span class="receipt" class:done><span class="mark" aria-hidden="true">{done ? "✓" : "✕"}</span> {text}{texts.history.action[outcome]}</span>

<style>
  .receipt {
    overflow-wrap: anywhere;
  }

  .mark {
    color: var(--color-warning);
  }

  .done .mark {
    color: var(--color-success);
  }
</style>

<script lang="ts">
  // One action's receipt (ADR-0132): a tick only when it was done, a cross
  // and how it ended otherwise. The mark is drawn for the eye; a screen
  // reader hears the words, which say the same.
  import { texts } from "../texts";
  import type { Lang } from "../protocol/Lang";
  import type { ActionOutcome } from "../texts";

  let {
    text,
    lang,
    outcome,
    cut = false,
  }: {
    text: string;
    /** The language of `text`, the core's words; how it ended is the HUD's (WCAG 3.1.2). */
    lang: Lang | undefined;
    outcome: ActionOutcome;
    /** Whether a long text is cut: how it ended then comes first, so it always shows. */
    cut?: boolean;
  } = $props();

  const done = $derived(outcome === "done" || outcome === "agreed");
  const before = $derived(cut ? texts.history.actionFirst[outcome] : "");
</script>

<span class="receipt" class:done><span class="mark" aria-hidden="true">{done ? "✓" : "✕"}</span> {before === "" ? "" : `${before} `}<span {lang}>{text}</span>{before === "" ? texts.history.action[outcome] : ""}</span>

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

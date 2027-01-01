<script lang="ts">
  // One action's receipt (ADR-0239): a tick only when it was done, a cross
  // and how it ended otherwise. The mark is drawn for the eye; a screen
  // reader hears the words, which say the same.
  import { texts } from "../texts";
  import Icon from "./Icon.svelte";
  import type { Lang } from "../protocol/Lang";
  import type { ActionOutcome } from "../texts";

  /** `lang` is the language of `text`, the core's words; how it ended is the HUD's (WCAG 3.1.2). */
  let { text, lang, outcome }: { text: string; lang: Lang | undefined; outcome: ActionOutcome } = $props();

  const done = $derived(outcome === "done" || outcome === "agreed");
</script>

<span class="receipt" class:done><span class="mark" aria-hidden="true"><Icon name={done ? "check" : "close"} /></span> <span {lang}>{text}</span>{texts.history.action[outcome]}</span>

<style>
  .receipt {
    overflow-wrap: anywhere;
  }

  .mark {
    display: inline-block;
    width: var(--icon-small);
    height: var(--icon-small);
    margin-right: var(--space-4);
    vertical-align: middle;
    color: var(--color-danger);
  }

  .done .mark {
    color: var(--color-success);
  }
</style>

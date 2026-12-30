<script lang="ts">
  // A keyboard key (`Ctrl`, `Maj`, `Espace`), as the listening settings show
  // the shortcuts.
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<kbd>{@render children()}</kbd>

<style>
  kbd {
    display: inline-block;
    padding: var(--space-4) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line-strong);
    border-bottom-width: var(--stroke-mark);
    border-radius: var(--radius);
    background: var(--color-surface);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-button);
    line-height: var(--leading-body);
  }
</style>

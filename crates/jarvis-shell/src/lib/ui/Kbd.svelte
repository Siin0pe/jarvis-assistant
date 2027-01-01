<script lang="ts">
  // A keyboard key (`Ctrl`, `Maj`, `Espace`), as the listening settings show
  // the shortcuts.
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<kbd class="text-caption">{@render children()}</kbd>

<style>
  kbd {
    display: inline-block;
    /* The mockup keeps 2 px above and below at every size. */
    padding: var(--stroke-mark) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line-strong);
    border-bottom-width: var(--stroke-mark);
    border-radius: var(--radius);
    background: var(--color-surface);
    color: var(--color-text);
    font-family: var(--font-condensed);
    letter-spacing: var(--tracking-button);
  }
</style>

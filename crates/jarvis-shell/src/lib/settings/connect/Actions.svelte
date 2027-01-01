<script lang="ts">
  // The row of buttons that ends a step, inside the window's scrolling area.
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<div class="foot">{@render children()}</div>

<style>
  /* The foot of the window: at its bottom right on every step, the main
     action first, in view while the step scrolls. */
  .foot {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-8);
    margin-top: auto;
    padding: var(--space-8) 0 var(--space-24);
    background: var(--panel-solid);
  }
</style>

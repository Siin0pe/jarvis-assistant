<script lang="ts">
  // The row of buttons that ends a step.
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<div>{@render children()}</div>

<style>
  div {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }
</style>

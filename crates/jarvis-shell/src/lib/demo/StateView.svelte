<script lang="ts">
  // Dev only: the store's state as text, until the screens exist (JAR-142
  // onwards), so a replay can be checked by eye and captured.
  import type { HudStore } from "../stores/hud.svelte";

  let { store }: { store: HudStore } = $props();
</script>

<section aria-label="Demo state">
  <pre>{JSON.stringify(store.state, null, 2)}</pre>
</section>

<style>
  section {
    height: 100%;
    overflow: auto;
    /* Light on dark, well past 4.5:1, whatever the theme under it. */
    background: #0b1418;
    color: #d8eef6;
  }
  pre {
    margin: 0;
    padding: 1rem;
    font-size: 0.75rem;
  }
</style>

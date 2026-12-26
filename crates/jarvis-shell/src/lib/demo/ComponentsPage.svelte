<script lang="ts">
  // Demo page `?demo=components` (dev only): every base component in each of
  // its states, then put together as the mockups use them, working with the
  // keyboard. `&theme=light` shows the light theme.
  import { onMount } from "svelte";
  import Compositions from "./Compositions.svelte";
  import { forcePseudoStates } from "./pseudoStates";
  import StatesTable from "./StatesTable.svelte";

  const theme = new URLSearchParams(location.search).get("theme") === "light" ? "light" : "dark";

  let page: HTMLElement | undefined = $state();
  onMount(() => {
    if (page) forcePseudoStates(page);
  });
</script>

<div class="page" data-theme={theme} bind:this={page}>
  <header>
    <p class="text-section">JARVIS</p>
    <h1 class="text-display">Composants de base</h1>
    <p class="text-caption">Chaque composant dans chacun de ses états, puis assemblés comme dans les maquettes.</p>
  </header>

  <h2 class="text-title">États</h2>
  <StatesTable />

  <h2 class="text-title">Assemblés</h2>
  <Compositions />
</div>

<style>
  .page {
    box-sizing: border-box;
    min-height: 100%;
    padding: var(--space-32) var(--space-48) var(--space-64);
    background: var(--color-bg);
    color: var(--color-text);
  }

  header p,
  h1 {
    margin: 0 0 var(--space-4);
  }

  h2 {
    margin: var(--space-32) 0 var(--space-16);
  }
</style>

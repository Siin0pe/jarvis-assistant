<script lang="ts">
  // Demo page `?demo=components` (dev only): every base component in each of
  // its states, then put together as the mockups use them, working with the
  // keyboard (JAR-135). `&theme=light` shows the light theme.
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
    <p class="text-brand">JARVIS</p>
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
    padding: var(--space-40) var(--space-56) var(--space-64);
    background: var(--color-bg);
    color: var(--color-text);
  }

  header p,
  h1 {
    margin: 0 0 var(--space-6);
  }

  h2 {
    margin: var(--space-40) 0 var(--space-16);
  }
</style>

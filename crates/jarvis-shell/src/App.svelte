<script lang="ts">
  // HUD root. Screens arrive with project 03 (JAR-17 onwards).
  import TokensPage from "./lib/demo/TokensPage.svelte";

  // Demo pages exist in development only (`?demo=…`), never in a release build.
  const demo = import.meta.env.DEV ? new URLSearchParams(location.search).get("demo") : null;
</script>

<main>
  {#if demo === "tokens"}
    <TokensPage />
  {/if}
</main>

<style>
  main {
    height: 100%;
  }
</style>

<script lang="ts">
  // HUD root. Screens arrive with project 03 (JAR-17 onwards).

  // Demo pages exist in development only (`?demo=…`): loaded on demand, so a
  // release build, where `import.meta.env.DEV` is false, ships none of them.
  const demo = import.meta.env.DEV ? new URLSearchParams(location.search).get("demo") : null;
  const tokensPage = demo === "tokens" ? import("./lib/demo/TokensPage.svelte") : null;
</script>

<main>
  {#if tokensPage}
    {#await tokensPage then { default: TokensPage }}
      <TokensPage />
    {/await}
  {/if}
</main>

<style>
  main {
    height: 100%;
  }
</style>

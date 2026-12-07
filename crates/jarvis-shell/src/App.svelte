<script lang="ts">
  // HUD root. Screens arrive with project 03 (JAR-142 onwards); the store
  // they read is fed by the core (JAR-17) or, in dev, by `?demo=` (JAR-133).
  import type { Component } from "svelte";
  import type { HudStore } from "./lib/stores/hud.svelte";

  let store: HudStore | null = $state(null);
  let page: Component | null = $state(null);
  let error: string | null = $state(null);
  let StateView: Component<{ store: HudStore }> | null = $state(null);

  $effect(() => {
    // `import.meta.env.DEV` is `false` in a production build: Vite drops
    // this branch and the demo modules with it.
    if (!import.meta.env.DEV) return;
    let stop = () => {};
    let closed = false;
    void (async () => {
      const { parseDemoParams } = await import("./lib/demo/params");
      const params = parseDemoParams(location.search);
      if (params === null) return;
      const { startDemo } = await import("./lib/demo/start");
      const demo = await startDemo(params);
      if (closed) {
        if (demo.kind === "replay") demo.stop();
        return;
      }
      if (demo.kind === "page") {
        page = demo.page;
        return;
      }
      stop = demo.stop;
      StateView = (await import("./lib/demo/StateView.svelte")).default;
      store = demo.store;
    })().catch((e: unknown) => {
      error = e instanceof Error ? e.message : String(e);
    });
    return () => {
      closed = true;
      stop();
    };
  });
</script>

<main>
  {#if error !== null}
    <p role="alert">{error}</p>
  {:else if page !== null}
    {@const Page = page}
    <Page />
  {:else if store !== null && StateView !== null}
    <StateView {store} />
  {/if}
</main>

<style>
  main {
    height: 100%;
  }
</style>

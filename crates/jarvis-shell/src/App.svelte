<script lang="ts">
  // HUD root. Screens arrive with project 03 (JAR-142 onwards); the store
  // they read is fed by the core (JAR-17) or, in dev, by `?demo=` (JAR-133).
  import type { Component } from "svelte";
  import type { HudStore } from "./lib/stores/hud.svelte";

  type View =
    | { kind: "page"; page: Component }
    | { kind: "replay"; store: HudStore; StateView: Component<{ store: HudStore }> }
    | { kind: "error"; message: string };

  let view: View | null = $state(null);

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
      const [{ startDemo }, { default: StateView }] = await Promise.all([
        import("./lib/demo/start"),
        import("./lib/demo/StateView.svelte"),
      ]);
      const demo = await startDemo(params);
      if (demo.kind === "replay") stop = demo.stop;
      if (closed) return stop();
      view = demo.kind === "page" ? demo : { kind: "replay", store: demo.store, StateView };
    })().catch((e: unknown) => {
      view = { kind: "error", message: e instanceof Error ? e.message : String(e) };
    });
    return () => {
      closed = true;
      stop();
    };
  });
</script>

<main>
  {#if view?.kind === "error"}
    <p role="alert">{view.message}</p>
  {:else if view?.kind === "page"}
    <view.page />
  {:else if view?.kind === "replay"}
    <view.StateView store={view.store} />
  {/if}
</main>

<style>
  main {
    height: 100%;
  }
</style>

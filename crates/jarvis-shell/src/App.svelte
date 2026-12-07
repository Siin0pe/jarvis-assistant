<script lang="ts">
  // HUD root. Screens arrive with project 03 (JAR-142 onwards); the store
  // they read is fed by the core through the shell's feed (JAR-137) or, in
  // dev, by `?demo=` (JAR-133). Until the screens exist, the core's state
  // shows on the bridge's diagnostic page.
  import { tick, type Component } from "svelte";
  import Live from "./lib/bridge/Live.svelte";
  import { CoreClock, TauriSource } from "./lib/bridge/feed";
  import { send } from "./lib/bridge/send";
  import { HudStore } from "./lib/stores/hud.svelte";

  type View =
    | { kind: "live"; store: HudStore }
    | { kind: "page"; page: Component }
    | { kind: "replay"; store: HudStore; StateView: Component<{ store: HudStore }> }
    | { kind: "error"; message: string };

  let view: View | null = $state(null);
  let feedError: string | null = $state(null);

  /** The core's events, through the shell. */
  function live(): () => void {
    const clock = new CoreClock();
    const store = new HudStore(clock);
    view = { kind: "live", store };
    return store.connect(new TauriSource(clock, (message) => (feedError = message)));
  }

  $effect(() => {
    // `import.meta.env.DEV` is `false` in a production build: Vite drops
    // the demo branch and the demo modules with it.
    if (!import.meta.env.DEV) return live();
    let stop = () => {};
    let closed = false;
    void (async () => {
      const { parseDemoParams } = await import("./lib/demo/params");
      const params = parseDemoParams(location.search);
      if (closed) return;
      if (params === null) {
        stop = live();
        return;
      }
      const [{ startDemo }, { default: StateView }] = await Promise.all([
        import("./lib/demo/start"),
        import("./lib/demo/StateView.svelte"),
      ]);
      const demo = await startDemo(params);
      if (demo.kind === "replay") stop = demo.stop;
      if (closed) return stop();
      view = demo.kind === "page" ? demo : { kind: "replay", store: demo.store, StateView };
      // The capture bench (JAR-134) waits for this before it captures.
      await tick();
      document.documentElement.dataset.demo = "ready";
    })().catch((e: unknown) => {
      view = { kind: "error", message: e instanceof Error ? e.message : String(e) };
      document.documentElement.dataset.demo = "error";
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
  {:else if view?.kind === "live"}
    <Live store={view.store} {send} error={feedError} />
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

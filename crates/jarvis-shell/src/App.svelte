<script lang="ts">
  // HUD root. In the app, the window's label picks its root: the main
  // window's screens or the reduced window's orb (JAR-136). The main
  // window's store is fed by the core through the shell's feed (JAR-137),
  // which brings the core's `ui.show`; in dev, `?demo=` (JAR-133) replaces
  // both windows.
  // A replay shows the full screen; `&state` shows the store as text.
  import { tick, type Component } from "svelte";
  import Live from "./lib/bridge/Live.svelte";
  import { CoreClock, TauriSource } from "./lib/bridge/feed";
  import { send } from "./lib/bridge/send";
  import type { Source } from "./lib/fullscreen/panels/sources";
  import { HudStore } from "./lib/stores/hud.svelte";
  import MainWindow from "./lib/windows/MainWindow.svelte";
  import OrbWindow from "./lib/windows/OrbWindow.svelte";
  import { tauriWindowFit } from "./lib/windows/fit";
  import { ORB_WINDOW, currentWindowLabel, tauriWindowSwitch } from "./lib/windows/switch";
  import { Visibility } from "./lib/windows/visibility.svelte";

  type View =
    | { kind: "page"; page: Component }
    | {
        kind: "replay";
        store: HudStore;
        openedAtMs: number;
        sources: Source[];
        Screen: Component<{ store: HudStore; openedAtMs: number; sources: Source[] }>;
      }
    | { kind: "error"; message: string };

  // `import.meta.env.DEV` is `false` in a production build: Vite drops the
  // demo branch and the demo modules with it.
  const demo = import.meta.env.DEV && new URLSearchParams(location.search).has("demo");
  const label = currentWindowLabel();
  const windows = tauriWindowSwitch();
  const fit = label === ORB_WINDOW ? tauriWindowFit() : undefined;

  let view: View | null = $state(null);
  let live: HudStore | null = $state(null);
  let feedError: string | null = $state(null);

  $effect(() => {
    if (demo) return;
    // Each window tells the core whether it is seen (§ 6.7); outside Tauri
    // (`npm run dev` without a demo) there is no core to tell.
    return new Visibility(document, label === null ? null : send).start();
  });

  $effect(() => {
    if (demo || label === ORB_WINDOW) return;
    // The main window follows the core's events, through the shell.
    const clock = new CoreClock();
    const store = new HudStore(clock);
    live = store;
    return store.connect(new TauriSource(clock, (message) => (feedError = message)));
  });

  $effect(() => {
    if (!import.meta.env.DEV || !demo) return;
    let stop = () => {};
    let closed = false;
    void (async () => {
      const { parseDemoParams } = await import("./lib/demo/params");
      const params = parseDemoParams(location.search);
      if (params === null) return;
      const [{ startDemo }, { demoSources }, { default: Screen }] = await Promise.all([
        import("./lib/demo/start"),
        import("./lib/demo/sources"),
        params.asText ? import("./lib/demo/StateView.svelte") : import("./lib/fullscreen/FullScreen.svelte"),
      ]);
      const started = await startDemo(params);
      if (started.kind === "replay") stop = started.stop;
      if (closed) return stop();
      view =
        started.kind === "page"
          ? started
          : {
              kind: "replay",
              store: started.store,
              openedAtMs: started.openedAtMs,
              sources: params.sources ? demoSources : [],
              Screen,
            };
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

{#if demo}
  <main class="demo">
    {#if view?.kind === "error"}
      <p role="alert">{view.message}</p>
    {:else if view?.kind === "page"}
      <view.page />
    {:else if view?.kind === "replay"}
      <view.Screen store={view.store} openedAtMs={view.openedAtMs} sources={view.sources} />
    {/if}
  </main>
{:else if label === ORB_WINDOW}
  <OrbWindow
    {fit}
    store={live}
    {send}
    onopen={() =>
      windows.restore().catch((e: unknown) => console.error("the main window could not be shown", e))}
  />
{:else}
  <MainWindow store={live} {send} {windows}>
    <!-- Until the full screen's own parts (JAR-145), it shows the bridge's
         live page and its first journey (JAR-137, JAR-141). -->
    {#if live !== null}
      <Live store={live} {send} error={feedError} />
    {/if}
  </MainWindow>
{/if}

<style>
  .demo {
    height: 100%;
  }
</style>

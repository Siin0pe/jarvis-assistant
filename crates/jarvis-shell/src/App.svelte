<script lang="ts">
  // HUD root. In the app, the window's label picks its root: the main
  // window's screens or the reduced window's orb. Each window's
  // store is fed by the core through its own feed from the shell, which
  // brings the core's `ui.show`; in dev, `?demo=` replaces
  // both windows.
  // A replay shows the full screen; `&state` shows the store as text.
  import { tick, type Component } from "svelte";
  import { CoreClock, TauriSource } from "./lib/bridge/feed";
  import { send } from "./lib/bridge/send";
  import type { ReplayProps } from "./lib/demo/start";
  import { HudStore } from "./lib/stores/hud.svelte";
  import MainWindow from "./lib/windows/MainWindow.svelte";
  import OrbWindow from "./lib/windows/OrbWindow.svelte";
  import { tauriWindowFit } from "./lib/windows/fit";
  import { ORB_WINDOW, currentWindowLabel, tauriWindowSwitch } from "./lib/windows/switch";
  import { Visibility } from "./lib/windows/visibility.svelte";
  import { texts } from "./lib/texts";

  type View =
    | { kind: "page"; page: Component }
    | { kind: "replay"; store: HudStore; props: ReplayProps; Screen: Component<{ store: HudStore } & ReplayProps> }
    | { kind: "error"; message: string };

  // `import.meta.env.DEV` is `false` in a production build: Vite drops the
  // demo branch and the demo modules with it.
  const demo = import.meta.env.DEV && new URLSearchParams(location.search).has("demo");
  const bridgePage = import.meta.env.DEV && new URLSearchParams(location.search).has("bridge");
  const label = currentWindowLabel();
  // Once the windows have moved, the shell looks at them again.
  const windows = tauriWindowSwitch(
    () => visibility.report(),
    // Full screen until the settings say otherwise, as Jarvis opens.
    () => (live?.state.settings?.display.mode ?? "fullscreen") === "fullscreen",
  );
  const fit = label === ORB_WINDOW ? tauriWindowFit() : undefined;

  let view: View | null = $state(null);
  let live: HudStore | null = $state(null);
  let feedError: string | null = $state(null);
  // A feed error stays shown until the core's next event is applied: the
  // feed goes on after a message it could not apply.
  $effect(() => {
    void live?.state.seq;
    feedError = null;
  });

  let Bridge: Component<{ store: HudStore; send: typeof send; error: string | null }> | null = $state(null);

  $effect(() => {
    if (!import.meta.env.DEV || !bridgePage) return;
    void import("./lib/bridge/Live.svelte").then((page) => (Bridge = page.default));
  });

  // Each window tells the core whether it is seen (§ 6.7); outside Tauri
  // (`npm run dev` without a demo) there is no core to tell. A hidden window
  // stops drawing its orb (§ 6.5).
  const visibility = new Visibility(document, label === null ? null : send);

  $effect(() => {
    if (demo) return;
    return visibility.start();
  });

  $effect(() => {
    if (demo) return;
    // Each window follows the core's events, through the shell: the shell
    // keeps one feed per window (`feed.rs`). The store exists from the
    // start, so the orb moves from the window's first frame, at rest until
    // the core's snapshot says otherwise.
    const clock = new CoreClock();
    const store = new HudStore(clock);
    live = store;
    return store.connect(
      new TauriSource(clock, (message) => {
        console.error("the core's event feed failed", message);
        feedError = message;
      }),
    );
  });

  $effect(() => {
    if (!import.meta.env.DEV || !demo) return;
    let stop = () => {};
    let closed = false;
    void (async () => {
      const { parseDemoParams } = await import("./lib/demo/params");
      const params = parseDemoParams(location.search);
      if (params === null) return;
      const [{ startDemo }, { default: Screen }] = await Promise.all([
        import("./lib/demo/start"),
        params.asText ? import("./lib/demo/StateView.svelte") : import("./lib/fullscreen/FullScreen.svelte"),
      ]);
      const started = await startDemo(params);
      if (started.kind === "replay") stop = started.stop;
      if (closed) return stop();
      view = started.kind === "page" ? started : { kind: "replay", store: started.store, props: started.props, Screen };
      // The capture bench waits for this before it captures.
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
      <view.Screen store={view.store} {...view.props} />
    {/if}
  </main>
{:else if label === ORB_WINDOW}
  <OrbWindow
    {fit}
    store={live}
    visible={visibility.visible}
    {send}
    onopen={() =>
      windows.restore().catch((e: unknown) => console.error("the main window could not be shown", e))}
  />
{:else}
  {#if Bridge !== null && live !== null}
    <Bridge store={live} {send} error={feedError} />
  {:else}
    <MainWindow store={live} {send} {windows} />
    {#if feedError !== null}
      <p class="feed-error" role="alert">{texts.bridge.feedFailed}</p>
    {/if}
  {/if}
{/if}

<style>
  .demo {
    height: 100%;
  }

  .feed-error {
    position: fixed;
    left: 50%;
    top: var(--space-24);
    transform: translateX(-50%);
    margin: 0;
    padding: var(--space-8) var(--space-14);
    font-size: var(--text-small);
    color: var(--color-danger);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-danger-line);
  }
</style>

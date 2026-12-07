<script lang="ts">
  // `?demo=nav[&t=<ms>][&screen=onboarding]`: both windows in one page.
  // The `navigation` stream of `jarvis-protocol` opens the settings, the
  // history, the orb, then full screen again; the reduced window is drawn
  // at the bottom right of a desktop, its real size. Dev only (JAR-136).
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import type { Screen } from "../nav/screen";
  import type { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { replayFixture } from "./fixtureReplay";
  import { exchangeSend, loadExchanges } from "./exchanges";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";

  let reduced = $state(false);
  let store: HudStore | null = $state(null);
  // The history opened by the stream reads the demo's recorded history.
  let history: { send: Send; clock: Clock } | null = $state(null);
  let stop = () => {};

  const windows: WindowSwitch = {
    reduce: async () => void (reduced = true),
    restore: async () => void (reduced = false),
  };

  const query = new URLSearchParams(location.search);
  const screen: Screen | undefined = query.get("screen") === "onboarding" ? { name: "onboarding" } : undefined;

  void (async () => {
    const params = parseDemoParams(location.search);
    if (params === null) return;
    const [replay, set] = await Promise.all([replayFixture("navigation", params), loadExchanges("history")]);
    if (replay === null) return;
    stop = replay.stop;
    if (set === null) return;
    history = { send: exchangeSend(set, demoSend), clock: { now: () => set.nowMs } };
    store = replay.store;
  })();

  onDestroy(() => stop());
</script>

{#if store !== null && history !== null}
  <div class="main" class:hidden={reduced}>
    <MainWindow {store} send={history.send} clock={history.clock} {windows} {screen} />
  </div>
  {#if reduced}
    <div class="desktop">
      <div class="orb-window">
        <OrbWindow onopen={() => void windows.restore()} />
      </div>
    </div>
  {/if}
{/if}

<style>
  .main {
    height: 100%;
  }

  .hidden {
    display: none;
  }

  .desktop {
    position: fixed;
    inset: 0;
    background: linear-gradient(160deg, #2a3340, #1b2129);
  }

  /* `tauri.conf.json`'s orb window: 96 × 96, 32 px from the work area (`hud_windows.rs`). */
  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 96px;
    height: 96px;
  }
</style>

<script lang="ts">
  // `?demo=nav[&t=<ms>][&screen=onboarding]`: both windows in one page.
  // The `navigation` stream of `jarvis-protocol` opens the settings, the
  // history, the orb, then full screen again; the reduced window is drawn
  // at the bottom right of a desktop, its real size. Dev only (JAR-136).
  import { onDestroy } from "svelte";
  import type { Screen } from "../nav/screen";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { loadFixture } from "./fixtures";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  let reduced = $state(false);
  let store: HudStore | null = $state(null);
  let stop = () => {};

  const windows: WindowSwitch = {
    reduce: async () => void (reduced = true),
    restore: async () => void (reduced = false),
  };

  const query = new URLSearchParams(location.search);
  const screen: Screen | undefined = query.get("screen") === "onboarding" ? { name: "onboarding" } : undefined;

  void (async () => {
    const params = parseDemoParams(location.search);
    const events = await loadFixture("navigation");
    if (params === null || events === null || events.length === 0) return;
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replay = new HudStore(clock);
    stop = replay.connect(new ReplaySource(events, clock));
    store = replay;
  })();

  onDestroy(() => stop());
</script>

{#if store !== null}
  <div class="main" class:hidden={reduced}>
    <MainWindow view={store.state.view} {windows} {screen} {store} />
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

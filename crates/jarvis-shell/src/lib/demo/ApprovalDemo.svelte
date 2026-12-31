<script lang="ts">
  // `?demo=card_*[&t=<ms>]`: the approval card replayed from a
  // card stream of `jarvis-protocol`, by the reduced window on a desktop
  // like mockup 02, in the full screen, or over the settings. The demo's
  // `send` takes the answer as the core would; the stream's own
  // `permission.decision` closes the card. Dev only.
  import { onDestroy } from "svelte";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { announced } from "./announce";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  /** Each card page: its stream and the window it is shown in. */
  const pages: Record<string, { fixture: string; fullscreen: boolean; settings?: boolean }> = {
    card_orb: { fixture: "permission_command", fullscreen: false },
    card_orb_untrusted: { fixture: "permission_untrusted", fullscreen: false },
    card_orb_delete: { fixture: "permission_ask", fullscreen: false },
    card_fullscreen: { fixture: "permission_command", fullscreen: true },
    card_settings: { fixture: "permission_untrusted", fullscreen: false, settings: true },
  };

  const params = parseDemoParams(location.search);
  const page = params === null ? undefined : pages[params.name];
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };

  let store: HudStore | null = $state(null);
  let stop = () => {};

  void (async () => {
    if (params === null || page === undefined) return;
    const events = await loadFixture(page.fixture);
    if (events === null || events.length === 0) return;
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replay = new HudStore(clock);
    stop = replay.connect(new ReplaySource(events, clock));
    store = replay;
  })();

  onDestroy(() => stop());
</script>

{#if store !== null && page !== undefined}
  {#if page.fullscreen}
    <div class="main">
      <MainWindow {windows} {store} send={announced(demoSend)} />
    </div>
  {:else if page.settings}
    <div class="main">
      <MainWindow {windows} {store} send={announced(demoSend)} screen={{ name: "settings", section: "general" }} />
    </div>
  {:else}
    <div class="desktop">
      <div class="app" aria-hidden="true"></div>
      <div class="orb-window">
        <OrbWindow onopen={() => {}} {store} send={announced(demoSend)} />
      </div>
    </div>
  {/if}
{:else}
  <p aria-busy="true"></p>
{/if}

<style>
  .main {
    height: 100%;
  }

  /* Mockup 02's desktop: a gradient and another application's window. */
  .desktop {
    position: fixed;
    inset: 0;
    background: linear-gradient(160deg, #2c353d, #1a2026);
  }

  .app {
    position: absolute;
    left: 64px;
    top: 56px;
    width: 820px;
    height: 520px;
    background: #eef1f3;
    border-radius: 8px;
    box-shadow: 0 20px 50px rgb(0 0 0 / 0.35);
  }

  /* The orb 40 px from the corner, as on the mockup; the window as tall as
     the card it will grow to hold. */
  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 416px;
    height: 560px;
  }
</style>

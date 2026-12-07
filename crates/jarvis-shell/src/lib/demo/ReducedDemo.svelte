<script lang="ts">
  // `?demo=reduced_bubble|reduced_notices|notices_fullscreen[&t=<ms>]`: the
  // status bubble and the notices (JAR-148), replayed from a stream of
  // `jarvis-protocol`, by the reduced window on a desktop like mockup 02, or
  // on the full screen. The demo's `send` accepts `notice.dismiss` as the
  // core does; the stream's own `notice.closed` closes the notices. Dev only.
  import { onDestroy } from "svelte";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  /** Each page: its stream and the window it is shown in. */
  const pages: Record<string, { fixture: string; fullscreen: boolean }> = {
    reduced_bubble: { fixture: "bubble_states", fullscreen: false },
    reduced_notices: { fixture: "notice_stack", fullscreen: false },
    notices_fullscreen: { fixture: "notice_stack", fullscreen: true },
  };

  const params = parseDemoParams(location.search);
  const page = params === null ? undefined : pages[params.name];
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {} };

  let store: HudStore | null = $state(null);
  let stop = () => {};

  let failure: string | null = $state(null);

  void (async () => {
    if (params === null || page === undefined) return;
    const events = await loadFixture(page.fixture);
    if (events === null || events.length === 0) throw new Error(`no events in fixture ${page.fixture}`);
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replay = new HudStore(clock);
    stop = replay.connect(new ReplaySource(events, clock));
    store = replay;
  })().catch((e: unknown) => {
    // The capture bench reads this rather than waiting for its timeout.
    failure = e instanceof Error ? e.message : String(e);
    document.documentElement.dataset.demo = "error";
  });

  onDestroy(() => stop());
</script>

{#if store !== null && page !== undefined}
  {#if page.fullscreen}
    <div class="main">
      <MainWindow view={null} {windows} {store} send={demoSend} />
    </div>
  {:else}
    <div class="desktop">
      <div class="app" aria-hidden="true"></div>
      <div class="orb-window">
        <OrbWindow onopen={() => {}} {store} send={demoSend} />
      </div>
    </div>
  {/if}
{:else if failure !== null}
  <p role="alert">{failure}</p>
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
    box-shadow: var(--shadow-window);
  }

  /* The orb 40 px from the corner, as on the mockup; the window drawn as
     large as it grows (`fit.ts` sizes the real one to its content). */
  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 560px;
    height: 600px;
  }
</style>

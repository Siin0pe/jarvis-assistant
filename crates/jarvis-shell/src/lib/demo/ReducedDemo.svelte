<script lang="ts">
  // `?demo=reduced_orb|reduced_menu|reduced_notices|reduced_answer|
  // notices_fullscreen[&t=<ms>]`: the orb alone, its menu, the notices or the
  // reply, replayed from a stream of
  // `jarvis-protocol`, by the reduced window on a desktop like mockup 02, or
  // on the full screen. The demo's `send` accepts `notice.dismiss` as the
  // core does; the stream's own `notice.closed` closes the notices. Dev only.
  import { onDestroy, tick } from "svelte";
  import type { Send } from "../bridge/send";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { loadFixture } from "./fixtures";
  import { showHomeLines } from "./home-lines";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";
  import { listedWith, study } from "./window-plugins";

  /** Each page: its stream and the window it is shown in. */
  const pages: Record<string, { fixture: string; fullscreen: boolean; menu?: boolean }> = {
    reduced_orb: { fixture: "rest", fullscreen: false },
    reduced_menu: { fixture: "rest", fullscreen: false, menu: true },
    reduced_notices: { fixture: "notice_stack", fullscreen: false },
    reduced_answer: { fixture: "answer_stream", fullscreen: false },
    notices_fullscreen: { fixture: "notice_stack", fullscreen: true },
  };

  // The mockup's five functions: the scripted list has no revision cards.
  const listing: Send = async (command) =>
    command.type === "plugin.list" ? listedWith(await demoSend(command), study()) : demoSend(command);
  const params = parseDemoParams(location.search);
  const page = params === null ? undefined : pages[params.name];
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };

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
    if (page.menu !== true) return;
    // The stream says nothing of the voice, whose item the menu offers once it did.
    replay.state.voiceOutput = true;
    await tick();
    document.querySelector(".orb-window button.orb")?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
  })().catch((e: unknown) => {
    // The capture bench reads this rather than waiting for its timeout.
    failure = e instanceof Error ? e.message : String(e);
    document.documentElement.dataset.demo = "error";
  });

  $effect(() => showHomeLines(store));

  onDestroy(() => stop());
</script>

{#if store !== null && page !== undefined}
  {#if page.fullscreen}
    <div class="main">
      <MainWindow {windows} {store} send={listing} />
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
    box-shadow: var(--shadow-card);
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

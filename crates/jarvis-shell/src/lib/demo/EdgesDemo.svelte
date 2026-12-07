<script lang="ts">
  // The full screen fed by a replayed fixture, its plugins listed by Rust's
  // `plugin.list` outcome (JAR-145). One page under four names, so the
  // capture bench reaches each case by name alone:
  // - `?demo=edges`: the web search of the mockup, four plugins;
  // - `?demo=edges_bare`: the same with no plugin host (only « Réglages »);
  // - `?demo=edges_starting`: the model loading, then ready;
  // - `?demo=edges_down`: the model server given up.
  // The header's clock reads the mockup's Tuesday, 1 December 2026, 09:42,
  // moved by the demo clock. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { Navigator } from "../nav/navigator.svelte";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import { HudStore } from "../stores/hud.svelte";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  /** The mockup's time, in the machine's time zone, whatever it is. */
  const MOCKUP_TIME = new Date(2026, 11, 1, 9, 42).getTime();

  let store: HudStore | null = $state(null);
  let wallClock: Clock | null = $state(null);
  let failure: string | null = $state(null);
  let stop = () => {};

  /** Each name's fixture, and whether its core lists plugins. */
  const CASES: Record<string, { fixture: string; plugins: boolean }> = {
    edges: { fixture: "web_search", plugins: true },
    edges_bare: { fixture: "web_search", plugins: false },
    edges_starting: { fixture: "model_starting", plugins: true },
    edges_down: { fixture: "model_down", plugins: true },
  };

  const params = parseDemoParams(location.search);
  const shown = CASES[params?.name ?? ""] ?? CASES.edges;
  const send: Send = !shown.plugins
      ? async (command) => ({ status: "rejected", error: { code: "unavailable", command: command.type } })
      : demoSend;
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {} });

  void (async () => {
    const name = shown.fixture;
    const events = await loadFixture(name);
    if (params === null || events === null || events.length === 0) {
      failure = `no fixture named ${name}`;
      return;
    }
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replay = new HudStore(clock);
    stop = replay.connect(new ReplaySource(events, clock));
    wallClock = { now: () => MOCKUP_TIME + clock.now() - events[0].tsMs };
    store = replay;
  })();

  onDestroy(() => stop());
</script>

{#if failure !== null}
  <p role="alert">{failure}</p>
{:else if store !== null && wallClock !== null}
  <Fullscreen {nav} {store} {send} {wallClock} />
{/if}

<script lang="ts">
  // The full screen fed by a replayed fixture, its plugins listed by Rust's
  // `plugin.list` outcome. One page under four names, so the
  // capture bench reaches each case by name alone:
  // - `?demo=edges`: the web search of the mockup, three icons in the bar;
  // - `?demo=edges_bare`: the same with no plugin listed (no chip; the header's
  //   corner actions stay);
  // - `?demo=edges_starting`: the model loading, then ready;
  // - `?demo=edges_down`: the model server given up;
  // - `?demo=edges_indicators`: a minute of telemetry, then a written answer
  //   during which the indicators move.
  // The header's clock reads the mockup's Tuesday, 1 December 2026, 09:42,
  // moved by the demo clock. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { Navigator } from "../nav/navigator.svelte";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import { HudStore } from "../stores/hud.svelte";
  import { loadFixture } from "./fixtures";
  import { demoSend, refuseAll } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  /** The mockup's time, in the machine's time zone, whatever it is. */
  const MOCKUP_TIME = new Date(2026, 11, 1, 9, 42).getTime();

  let replay: { store: HudStore; wallClock: Clock } | null = $state(null);
  let failure: string | null = $state(null);
  let stop = () => {};

  /** Each name's fixture, and whether its core lists plugins. */
  const CASES: Record<string, { fixture: string; plugins: boolean }> = {
    edges: { fixture: "web_search", plugins: true },
    edges_bare: { fixture: "web_search", plugins: false },
    edges_starting: { fixture: "model_starting", plugins: true },
    edges_down: { fixture: "model_down", plugins: true },
    edges_indicators: { fixture: "indicators", plugins: true },
  };

  const shown = CASES[new URLSearchParams(location.search).get("demo") ?? ""] ?? CASES.edges;
  const send: Send = shown.plugins ? demoSend : refuseAll;
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false });

  void (async () => {
    const params = parseDemoParams(location.search);
    const events = await loadFixture(shown.fixture);
    if (params === null || events === null || events.length === 0) {
      failure = `no fixture named ${shown.fixture}`;
      return;
    }
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const store = new HudStore(clock);
    stop = store.connect(new ReplaySource(events, clock));
    replay = { store, wallClock: { now: () => MOCKUP_TIME + clock.now() - events[0].tsMs } };
  })().catch((e: unknown) => {
    failure = e instanceof Error ? e.message : String(e);
  });

  onDestroy(() => stop());
</script>

{#if failure !== null}
  <p role="alert">{failure}</p>
{:else if replay !== null}
  <Fullscreen {nav} store={replay.store} {send} wallClock={replay.wallClock} />
{/if}

<script lang="ts">
  // The full screen fed by a replayed fixture, its plugins listed by Rust's
  // `plugin.list` outcome. One page under four names, so the
  // capture bench reaches each case by name alone:
  // - `?demo=edges`: the web search of the mockup, an icon in the bar for each function with a window;
  // - `?demo=home`: every zone at once, a message among them;
  // - `?demo=edges_bare`: the same with no plugin listed (no chip; the header's
  //   corner actions stay);
  // - `?demo=edges_starting`: the model loading, then ready;
  // - `?demo=edges_down`: the model server given up;
  // - `?demo=edges_indicators`: a minute of telemetry, then a written answer
  //   during which the indicators move.
  // `&accounts=1` adds a connected Google Agenda and Gmail, for the account
  // suggestions at rest (`?demo=edges&fixture=long_answer&accounts=1`).
  // `&mic=none|failed` takes the microphone or the voice away, `&sound=off`
  // cuts Jarvis's voice, `&net=off` the internet.
  // The header's clock reads the mockup's Tuesday, 1 December 2026, 09:42,
  // moved by the demo clock. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { Navigator } from "../nav/navigator.svelte";
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { FunctionBar } from "../protocol/FunctionBar";
  import type { Notice } from "../protocol/Notice";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import type { Telemetry } from "../stores/hud";
  import { HudStore } from "../stores/hud.svelte";
  import { showHomeLines } from "./home-lines";
  import { loadFixture } from "./fixtures";
  import { demoSend, refuseAll } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";
  import { listedWith, study } from "./window-plugins";

  /** The mockup's time, in the machine's time zone, whatever it is. */
  const MOCKUP_TIME = new Date(2026, 11, 1, 9, 42).getTime();

  const HOME_NOTICE: Notice = {
    id: "demo-home",
    pluginId: null,
    level: "info",
    text: "Rappel : appeler Alex.",
    spoken: false,
    actions: [],
  };

  const NO_MEASURE: Telemetry = {
    vramUsedMib: null,
    vramTotalMib: null,
    gpuPercent: null,
    gpuName: null,
    cpuPercent: null,
    online: null,
    tokensPerSecond: null,
    lastFirstTokenMs: null,
    lastFirstWordMs: null,
    contextUsedTokens: 0,
    contextMaxTokens: 0,
  };

  let replay: { store: HudStore; wallClock: Clock } | null = $state(null);
  let failure: string | null = $state(null);
  let stop = () => {};

  /** Each name's fixture, and whether its core lists plugins. */
  const CASES: Record<string, { fixture: string; plugins: boolean }> = {
    edges: { fixture: "web_search", plugins: true },
    home: { fixture: "web_search", plugins: true },
    edges_bare: { fixture: "web_search", plugins: false },
    edges_starting: { fixture: "model_starting", plugins: true },
    edges_down: { fixture: "model_down", plugins: true },
    edges_indicators: { fixture: "indicators", plugins: true },
  };

  const search = new URLSearchParams(location.search);
  const shown = CASES[search.get("demo") ?? ""] ?? CASES.edges;
  const fixture = search.get("fixture") ?? shown.fixture;
  const theme = search.get("theme");
  if (theme === "light" || theme === "dark") document.documentElement.dataset.theme = theme;
  const barParam = search.get("bar");
  const bar: FunctionBar | null = barParam === "left" || barParam === "top" || barParam === "right" ? barParam : null;
  // The mockup's five functions: the scripted list has no revision cards.
  const listing: Send = async (command) =>
    command.type === "plugin.list" ? listedWith(await demoSend(command), study()) : demoSend(command);
  const base: Send = shown.plugins ? listing : refuseAll;
  const CONNECTIONS: CommandOutcome = {
    status: "connections",
    connections: [
      {
        connection: {
          kind: "online",
          id: "demo-calendar",
          name: "Google Agenda",
          url: "https://calendarmcp.googleapis.com/mcp/v1",
          publisher: "Google",
        },
        state: {
          status: "connected",
          tools: [
            {
              name: "list_events",
              description: "",
              effect: { changes: true, reversible: true, leaves: true, ask: "default" },
              suggestion: { en: "What's on my calendar?", fr: "Qu'est-ce que j'ai de prévu ?" },
            },
          ],
        },
      },
      {
        connection: {
          kind: "online",
          id: "demo-gmail",
          name: "Gmail",
          url: "https://gmailmcp.googleapis.com/mcp/v1",
          publisher: "Google",
        },
        state: {
          status: "connected",
          tools: [
            {
              name: "search_threads",
              description: "",
              effect: { changes: true, reversible: true, leaves: true, ask: "default" },
              suggestion: { en: "Search my e-mails", fr: "Cherche dans mes e-mails" },
            },
          ],
        },
      },
    ],
  };
  const accounts = search.get("accounts") === "1";
  const send: Send = accounts
    ? (command: Command) => (command.type === "connection.list" ? Promise.resolve(CONNECTIONS) : base(command))
    : base;
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false });

  void (async () => {
    const params = parseDemoParams(location.search);
    const events = await loadFixture(fixture);
    if (params === null || events === null || events.length === 0) {
      failure = `no fixture named ${fixture}`;
      return;
    }
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const store = new HudStore(clock);
    stop = store.connect(new ReplaySource(events, clock));
    replay = { store, wallClock: { now: () => MOCKUP_TIME + clock.now() - events[0].tsMs } };
  })().catch((e: unknown) => {
    failure = e instanceof Error ? e.message : String(e);
  });

  $effect(() => {
    const settings = replay?.store.state.settings;
    if (bar !== null && replay !== null && settings != null && settings.functionBar !== bar) {
      replay.store.state.settings = { ...settings, functionBar: bar };
    }
  });

  // No fixture downloads a model: `&model=downloading` sets that state.
  $effect(() => {
    if (search.get("model") === "downloading" && replay !== null && replay.store.state.model?.state !== "downloading") {
      replay.store.state.model = { state: "downloading", file: "model.gguf", doneBytes: 42, totalBytes: 100 };
    }
  });

  $effect(() => {
    const mic = search.get("mic");
    if (replay === null || (mic !== "none" && mic !== "failed")) return;
    const health = mic === "none" ? "no_device" : "failed";
    if (replay.store.state.voice?.state !== health) {
      replay.store.state.voice = mic === "none" ? { state: "no_device" } : { state: "failed", reason: "demo" };
    }
  });

  // No fixture loses the internet: `&net=off` sets that state.
  $effect(() => {
    if (search.get("net") !== "off" || replay === null || replay.store.state.telemetry?.online === false) return;
    replay.store.state.telemetry = { ...(replay.store.state.telemetry ?? NO_MEASURE), online: false };
  });

  $effect(() => {
    if (search.get("sound") === "off" && replay !== null && replay.store.state.voiceOutput !== false) {
      replay.store.state.voiceOutput = false;
    }
  });

  $effect(() => {
    if (search.get("demo") === "home" && replay !== null && replay.store.state.notices.length === 0) {
      replay.store.state.notices = [HOME_NOTICE];
    }
  });

  $effect(() => showHomeLines(replay?.store));

  onDestroy(() => stop());
</script>

{#if failure !== null}
  <p role="alert">{failure}</p>
{:else if replay !== null}
  <Fullscreen
    {nav}
    store={replay.store}
    {send}
    wallClock={replay.wallClock}
    appearance={theme === "light" ? "light" : "dark"}
  />
{/if}

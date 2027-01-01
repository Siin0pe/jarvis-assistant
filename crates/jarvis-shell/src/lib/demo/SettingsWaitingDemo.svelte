<script lang="ts">
  // `?demo=settings_waiting[&theme=light][&t=<ms>]`: the settings while
  // Jarvis asks for approval, sends a notice with a plugin button and
  // answers a turn: the card alone shows, and is captured in both themes.
  // `?demo=settings_notice` sends the mockup's notice alone. Dev only.
  import { onDestroy } from "svelte";
  import type { Clock } from "../clock";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import { HudStore } from "../stores/hud.svelte";
  import MainWindow from "../windows/MainWindow.svelte";
  import type { WindowSwitch } from "../windows/switch";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  const light = new URLSearchParams(location.search).get("theme") === "light";
  const params = parseDemoParams(location.search);
  const windows: WindowSwitch = { reduce: async () => {}, restore: async () => {}, reduced: async () => false };
  const MOCKUP_TIME = new Date(2026, 11, 1, 9, 42).getTime();
  const clock: Clock = { now: () => MOCKUP_TIME };

  let store: HudStore | null = $state(null);
  let stop = () => {};

  void (async () => {
    if (params === null) return;
    const [cardEvents, noticeEvents] = await Promise.all([
      loadFixture("permission_command"),
      loadFixture("notice_stack"),
    ]);
    if (cardEvents === null || noticeEvents === null) return;
    const started = cardEvents.find((e) => e.event.type === "turn.started");
    const request = cardEvents.find((e) => e.event.type === "permission.request");
    const notice = noticeEvents.find((e) => e.event.type === "notice");
    if (started === undefined || request === undefined || notice === undefined) return;

    const base = 10_000;
    // The comparison bench measures this notice against the mockup's: its words.
    const failure: EventEnvelope = {
      seq: 3,
      tsMs: base,
      turnId: null,
      event: {
        type: "notice",
        notice: {
          id: "notice-agenda",
          pluginId: null,
          level: "error",
          text: "La fonction Agenda est coupée : elle a planté trois fois de suite.",
          spoken: false,
          actions: [],
        },
      },
    };

    let events: EventEnvelope[] = [
      {
        seq: 1,
        tsMs: base,
        turnId: null,
        event: { type: "theme.changed", theme: { pluginId: null, appearance: light ? "light" : "dark" } },
      },
      { seq: 2, tsMs: base, turnId: null, event: { type: "listen.state", state: "active" } },
      { ...notice, seq: 3, tsMs: base },
      { ...started, seq: 4, tsMs: base },
      {
        seq: 5,
        tsMs: base,
        turnId: started.turnId,
        event: { type: "turn.delta", text: "Je lance les tests de l'API dès ton accord." },
      },
      { ...request, seq: 6, tsMs: base },
    ];
    if (params.name === "settings_notice") events = [...events.slice(0, 2), failure];

    const replayClock = new ReplayClock(base, params.atMs, params.speed);
    const replay = new HudStore(replayClock);
    stop = replay.connect(new ReplaySource(events, replayClock));
    store = replay;
  })();

  onDestroy(() => stop());
</script>

{#if store !== null}
  <MainWindow {store} send={demoSend} {windows} {clock} screen={{ name: "settings", section: "general" }} />
{:else}
  <p aria-busy="true"></p>
{/if}

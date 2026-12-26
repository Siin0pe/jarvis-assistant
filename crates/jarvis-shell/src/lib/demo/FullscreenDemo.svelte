<script lang="ts">
  // `?demo=fullscreen&fixture=<name>[&t=<ms>]`: the full screen fed by a
  // replayed fixture, the request and the answer at the bottom.
  // A fixture whose first request is typed late enough also plays the
  // typing, by the demo clock: a character every 80 ms, ending 200 ms
  // before the fixture's `turn.started` (`typed_stop`). `&minimal=1` shows
  // the minimal view. Commands go nowhere: the replay plays the core's
  // answer. Dev only.
  import { onDestroy } from "svelte";
  import { Navigator } from "../nav/navigator.svelte";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import recorded from "../protocol/fixtures/outcomes/settings.get.json";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { announced } from "./announce";
  import { replayFixture } from "./fixtureReplay";
  import { parseDemoParams } from "./params";

  /** The demo's typing speed, and the pause before Enter. */
  const TYPING = { perCharMs: 80, pauseMs: 200 };

  let store: HudStore | null = $state(null);
  let draft: string | undefined = $state();
  let failure: string | null = $state(null);
  let stop = () => {};
  let destroyed = false;

  const nav = new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false });
  const send = announced(async () => ({ status: "accepted" }));

  void (async () => {
    const params = parseDemoParams(location.search);
    if (params === null) return;
    const name = new URLSearchParams(location.search).get("fixture") ?? "answer_stream";
    const replay = await replayFixture(name, params);
    if (replay === null) throw new Error(`no fixture named ${name}`);
    if (destroyed) return replay.stop();
    stop = replay.stop;
    if (params.atMs !== null) draft = typed(replay.events, params.atMs);
    if (new URLSearchParams(location.search).has("minimal")) showMinimal(replay.store);
    store = replay.store;
  })().catch((e: unknown) => {
    failure = e instanceof Error ? e.message : String(e);
  });

  function showMinimal(replayed: HudStore): void {
    const base = replayed.state.settings ?? (recorded.settings as CoreSettings);
    const settings = { ...base, display: { ...base.display, minimalView: true } };
    replayed.receive({ seq: 0, tsMs: 0, turnId: null, event: { type: "settings.changed", settings } });
  }

  /** What the user has typed `atMs` into the fixture: its first typed request, before it is sent. */
  function typed(events: EventEnvelope[], atMs: number): string | undefined {
    const sent = events.find((e) => e.event.type === "turn.started");
    if (sent?.event.type !== "turn.started" || sent.event.input.source !== "text") return undefined;
    const text = sent.event.input.text;
    const sentMs = sent.tsMs - events[0].tsMs;
    const fromMs = sentMs - TYPING.pauseMs - text.length * TYPING.perCharMs;
    if (fromMs < 0 || atMs < fromMs || atMs >= sentMs) return undefined;
    return text.slice(0, Math.floor((atMs - fromMs) / TYPING.perCharMs));
  }

  onDestroy(() => {
    destroyed = true;
    stop();
  });
</script>

{#if failure !== null}
  <p role="alert">{failure}</p>
{:else if store !== null}
  <Fullscreen {nav} {store} {send} {draft} />
{/if}

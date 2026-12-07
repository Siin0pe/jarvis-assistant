<script lang="ts">
  // `?demo=fullscreen&fixture=<name>[&t=<ms>]`: the full screen fed by a
  // replayed fixture, the request and the answer at the bottom (JAR-143).
  // `typed_stop` also plays the user's typing, by the demo clock: the
  // field opens at 0.3 s, a character every 80 ms, then the request is sent
  // at 3 s as the fixture's `turn.started`; « Arrêter » ends the turn.
  // Commands go nowhere: the replay plays the core's answer. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import { Navigator } from "../nav/navigator.svelte";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import { HudStore } from "../stores/hud.svelte";
  import { loadFixture } from "./fixtures";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  /** The typing that `typed_stop` plays before its turn starts. */
  const TYPING = { text: "Résume la réunion de lundi", fromMs: 300, perCharMs: 80, sentMs: 3_000 };

  let store: HudStore | null = $state(null);
  let draft: string | undefined = $state();
  let failure: string | null = $state(null);
  let stop = () => {};
  let destroyed = false;

  const nav = new Navigator({ reduce: async () => {}, restore: async () => {} });
  const send: Send = async () => ({ status: "accepted" });

  void (async () => {
    const params = parseDemoParams(location.search);
    if (params === null) return;
    const name = new URLSearchParams(location.search).get("fixture") ?? "answer_stream";
    const events = await loadFixture(name);
    if (destroyed) return;
    if (events === null || events.length === 0) {
      failure = `no fixture named ${name}`;
      return;
    }
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replay = new HudStore(clock);
    stop = replay.connect(new ReplaySource(events, clock));
    if (name === "typed_stop" && params.atMs !== null) draft = typed(params.atMs);
    store = replay;
  })().catch((e: unknown) => {
    failure = e instanceof Error ? e.message : String(e);
  });

  /** What the user has typed `atMs` into `typed_stop`; nothing once it is sent. */
  function typed(atMs: number): string | undefined {
    if (atMs < TYPING.fromMs || atMs >= TYPING.sentMs) return undefined;
    return TYPING.text.slice(0, Math.floor((atMs - TYPING.fromMs) / TYPING.perCharMs));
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

<script lang="ts">
  // `?demo=function_window` (and `function_window_light`, `_top`,
  // `_right`): the full screen with its bar of functions on that side and
  // the reminders' window opened beside its icon; `function_window_study`
  // (and `_study_light`) opens the revision cards' window,
  // `mail_templates_window` (and `_light`) the mail templates' window, and
  // `files_window` (and `_light`) the files' window on a journal of the last
  // changes, `notes_window` (and `_light`) the notes' window. The page is
  // served by `npm run dev` as the shell serves it
  // (`plugin-windows.dev.ts`), against a core played here, on data kept in
  // memory (`window-plugins.ts`): the page's reads come back as the core's
  // answer, and each change is a turn whose events reach the HUD as the
  // core's would. The plugins are listed by Rust's `plugin.list` outcome,
  // the state by the `web_search` fixture. Dev only.
  import { onDestroy, tick } from "svelte";
  import type { Send } from "../bridge/send";
  import { WindowPlaces } from "../function-window/place";
  import { Navigator } from "../nav/navigator.svelte";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { FunctionBar } from "../protocol/FunctionBar";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import { HudStore } from "../stores/hud.svelte";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";
  import { files, mailTemplates, notes, reminders, study } from "./window-plugins";

  const demo = new URLSearchParams(location.search).get("demo") ?? "";
  const light = demo.endsWith("_light") || new URLSearchParams(location.search).get("theme") === "light";
  const side: FunctionBar = demo.endsWith("_top") ? "top" : demo.endsWith("_right") ? "right" : "left";
  const plugin = demo.startsWith("function_window_study")
    ? study()
    : demo.startsWith("mail_templates")
      ? mailTemplates()
      : demo.startsWith("files_window")
        ? files()
        : demo.startsWith("notes_window")
          ? notes()
          : reminders();
  // The page reads the tokens of the document's root, as in the app.
  document.documentElement.dataset.theme = light ? "light" : "dark";
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false }, { name: "fullscreen" });
  /** No place kept: each capture opens the window beside its icon. */
  const places = new WindowPlaces(null);

  const listeners = new Set<(envelope: EventEnvelope) => void>();
  let seq = 0;
  let turns = 0;

  function emit(turnId: string, event: unknown): void {
    const envelope = { seq: ++seq, tsMs: seq, turnId, event } as unknown as EventEnvelope;
    for (const listener of listeners) listener(envelope);
  }

  const send: Send = async (command) => {
    if (command.type === "plugin.list") {
      const outcome = structuredClone(await demoSend(command)) as CommandOutcome;
      if (outcome.status !== "plugins") return outcome;
      const added = outcome.plugins.some((known) => known.manifest.plugin.id === plugin.id) ? null : plugin.info(outcome.plugins);
      return added === null ? outcome : { ...outcome, plugins: [...outcome.plugins, added] };
    }
    if (command.type !== "tool.run") return await demoSend(command);
    const turnId = `w${++turns}`;
    const args = command.arguments as Record<string, unknown>;
    const text = plugin.answer(command.tool, args);
    if (plugin.reads.has(command.tool)) {
      const result = { callId: `${turnId}.1`, content: [{ type: "text", text }], outcome: "done", undo: null };
      return { status: "tool_answered", result } as Awaited<ReturnType<Send>>;
    }
    // As the core does: the turn starts and runs, then the outcome comes.
    const call = { id: `${turnId}.1`, pluginId: plugin.id, tool: command.tool, arguments: args, decision: null, summary: null };
    emit(turnId, { type: "tool.call", call });
    const result = { callId: call.id, content: [{ type: "text", text }], outcome: "done", undo: null };
    emit(turnId, { type: "tool.result", result, durationMs: null });
    emit(turnId, { type: "turn.ended", status: "done", latency: {}, error: null });
    return { status: "turn_started", turnId } as Awaited<ReturnType<Send>>;
  };

  let store: HudStore | null = $state(null);
  /** The demo loads until the window is open; its frame then says it loads until its page is ready. */
  let opening = $state(true);
  let stop = () => {};
  void (async () => {
    const params = parseDemoParams(location.search);
    const events = await loadFixture("web_search");
    if (params === null || events === null || events.length === 0) return;
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replayed = new HudStore(clock);
    stop = replayed.connect(new ReplaySource(events, clock));
    store = replayed;
    // Open the function's window from its icon, once the bar is drawn.
    for (let i = 0; i < 100; i++) {
      await tick();
      const button = document.querySelector<HTMLButtonElement>(`.bar [data-plugin="${plugin.id}"]`);
      if (button !== null) {
        button.click();
        await tick();
        break;
      }
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    opening = false;
  })();
  onDestroy(() => stop());

  // The bar on the side this demo shows, as the core's settings would say.
  $effect(() => {
    const settings = store?.state.settings;
    if (store !== null && settings != null && settings.functionBar !== side) {
      store.state.settings = { ...settings, functionBar: side };
    }
  });

  /** The page as `npm run dev` serves it. */
  function page(plugin: PluginInfo): string | null {
    const file = plugin.manifest.front?.window?.page.split("/").pop();
    return file === undefined ? null : `/jarvis-plugin/${plugin.manifest.plugin.id}/${file}`;
  }
</script>

<div class="demo" aria-busy={opening}>
  {#if store !== null}
    <Fullscreen
      {nav}
      {store}
      {send}
      appearance={light ? "light" : "dark"}
      {page}
      {places}
      listen={(listener) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      }}
    />
  {/if}
</div>

<style>
  .demo {
    position: fixed;
    inset: 0;
  }
</style>

<script lang="ts">
  // `?demo=function_window` (and `function_window_light`): the reminders'
  // window in its frame, its page served by `npm run dev` as the shell
  // serves it (`plugin-windows.dev.ts`), against a core played here: each
  // `tool.run` of the page starts a turn whose call and result reach the
  // page as the core's events would, on a list kept in memory. The plugins
  // are listed by Rust's `plugin.list` outcome, the state by the
  // `web_search` fixture. Dev only.
  import { onDestroy } from "svelte";
  import type { Send } from "../bridge/send";
  import { Navigator } from "../nav/navigator.svelte";
  import type { EventEnvelope } from "../protocol/EventEnvelope";
  import type { PluginId } from "../protocol/PluginId";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import Fullscreen from "../screens/Fullscreen.svelte";
  import FunctionWindow from "../screens/FunctionWindow.svelte";
  import { HudStore } from "../stores/hud.svelte";
  import { loadFixture } from "./fixtures";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock, ReplaySource } from "./replay";

  const REMINDERS = "jarvis.reminders" as PluginId;
  const light = new URLSearchParams(location.search).get("demo") === "function_window_light";
  // The page reads the tokens of the document's root, as in the app.
  document.documentElement.dataset.theme = light ? "light" : "dark";
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {} }, { name: "function", plugin: REMINDERS });

  /** The demo's reminders, in the plugin's own words. */
  const list = new Map([
    ["r1", ["Appeler Paul", "once", "2026-12-14 09:00"]],
    ["r2", ["Sortir les poubelles", "every Monday, Thursday", "2026-12-15 19:30"]],
    ["r3", ["Payer le loyer", "every month", "2027-01-05 08:00"]],
  ]);
  const listeners = new Set<(envelope: EventEnvelope) => void>();
  let seq = 0;
  let turns = 0;

  function listed(): string {
    if (list.size === 0) return "No reminder.";
    return [...list].map(([id, [text, repeat, next]]) => `- ${id}: « ${text} » (${repeat}), next ${next} (UTC+01:00)`).join("\n");
  }

  /** What the plugin answers `tool` with `args`, the list changed as it would. */
  function answer(tool: string, args: Record<string, unknown>): string {
    const id = String(args.id ?? "");
    if (tool === "reminders.done") list.delete(id);
    if (tool === "reminders.update" && list.has(id)) list.get(id)![2] = String(args.at).replace("T", " ");
    if (tool === "reminders.create") list.set(`r${list.size + 10}`, [String(args.text), "once", String(args.at).replace("T", " ")]);
    return tool === "reminders.list" ? listed() : "Done.";
  }

  function emit(turnId: string, event: unknown): void {
    const envelope = { seq: ++seq, tsMs: seq, turnId, event } as unknown as EventEnvelope;
    for (const listener of listeners) listener(envelope);
  }

  const send: Send = async (command) => {
    if (command.type !== "tool.run") return await demoSend(command);
    const turnId = `w${++turns}`;
    const args = command.arguments as Record<string, unknown>;
    const text = answer(command.tool, args);
    // After the outcome, as the core's events follow its answer.
    setTimeout(() => {
      const call = { id: `${turnId}.1`, pluginId: REMINDERS, tool: command.tool, arguments: args, decision: null, summary: null };
      emit(turnId, { type: "tool.call", call });
      const result = { callId: call.id, content: [{ type: "text", text }], outcome: "done", undo: null };
      emit(turnId, { type: "tool.result", result, durationMs: null });
      emit(turnId, { type: "turn.ended", status: "done", latency: {}, error: null });
    });
    return { status: "turn_started", turnId } as Awaited<ReturnType<Send>>;
  };

  let store: HudStore | null = $state(null);
  let stop = () => {};
  void (async () => {
    const params = parseDemoParams(location.search);
    const events = await loadFixture("web_search");
    if (params === null || events === null || events.length === 0) return;
    const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
    const replayed = new HudStore(clock);
    stop = replayed.connect(new ReplaySource(events, clock));
    store = replayed;
  })();
  onDestroy(() => stop());

  /** The page as `npm run dev` serves it. */
  function page(plugin: PluginInfo): string | null {
    const file = plugin.manifest.front?.window?.page.split("/").pop();
    return file === undefined ? null : `/jarvis-plugin/${plugin.manifest.plugin.id}/${file}`;
  }
</script>

<div class="demo">
  {#if store !== null}
    {#if nav.screen.name === "function"}
      <FunctionWindow
        {nav}
        plugin={nav.screen.plugin}
        hud={store.state}
        {send}
        listen={(listener) => {
          listeners.add(listener);
          return () => listeners.delete(listener);
        }}
        appearance={light ? "light" : "dark"}
        {page}
      />
    {:else}
      <Fullscreen {nav} {store} {send} />
    {/if}
  {/if}
</div>

<style>
  .demo {
    position: fixed;
    inset: 0;
  }
</style>

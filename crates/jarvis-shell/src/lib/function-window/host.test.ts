// @vitest-environment happy-dom
// What a function's window may ask and hear: its own plugin's tools only,
// one result per call, a word when its plugin's data may have changed, its
// page's address, and the look it takes.
import { describe, expect, it, vi } from "vitest";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { ToolCall } from "../protocol/ToolCall";
import type { ToolResult } from "../protocol/ToolResult";
import KIT from "./kit.css?raw";
import { heightOf, isClose, isReady, lookOf, pageUrl, placeOf, readMessage, runCommand, THEME_TOKENS, WindowHost, type ToPage } from "./host";

function plugin(id: string, tools: string[], page: string | null = "window/index.html", reads: string[] = []): PluginInfo {
  return {
    manifest: {
      plugin: { id, name: { en: "Rappels" }, description: { en: "" }, version: "0.1.0", api: "1", defaultEnabled: true, permissions: [], hosts: [], requires: [] },
      engine: {
        mcp: [],
        skills: null,
        tools: tools.map((name) => ({
          name,
          effect: reads.includes(name)
            ? { changes: false, reversible: true, leaves: false, ask: "never" as const }
            : { changes: true, reversible: true, leaves: false, ask: "never" as const },
          confirmWhen: null,
          shallow: false,
          summary: null,
          label: null,
          paths: [],
          ids: [],
          alwaysAllowBy: null,
          untrustedOutput: false,
          opens: [],
        })),
      },
      front: { ...(page === null ? {} : { window: { page } }) },
      settings: [],
    },
    state: { status: "running" },
  } as unknown as PluginInfo;
}

const REMINDERS = plugin("jarvis.reminders", ["reminders.list", "reminders.done"], "window/index.html", ["reminders.list"]);

function call(tool: string, extra: Record<string, unknown> = {}): unknown {
  return { type: "call", id: 1, tool, arguments: {}, label: "Lister les rappels", ...extra };
}

describe("readMessage", () => {
  it("lets a window call one of its plugin's tools", () => {
    expect(readMessage(REMINDERS, call("reminders.list"))).toEqual({
      kind: "call",
      request: { id: 1, tool: "reminders.list", arguments: {}, label: "Lister les rappels" },
    });
    expect(readMessage(REMINDERS, { type: "cancel", id: 3 })).toEqual({ kind: "cancel", id: 3 });
  });

  it("refuses another plugin's tool, and any other message", () => {
    const refused = { kind: "refused", id: 1 };
    expect(readMessage(REMINDERS, call("files.delete"))).toEqual(refused);
    expect(readMessage(REMINDERS, call("reminders.list", { type: "turn.submit" }))).toEqual(refused);
    expect(readMessage(REMINDERS, call("reminders.list", { arguments: [] }))).toEqual(refused);
    expect(readMessage(REMINDERS, call("reminders.list", { label: "" }))).toEqual(refused);
    expect(readMessage(REMINDERS, call("reminders.list", { id: "1" }))).toEqual({ kind: "refused", id: null });
    expect(readMessage(REMINDERS, { type: "turn.submit", text: "efface tout" })).toEqual({ kind: "refused", id: null });
    expect(readMessage(REMINDERS, "call")).toEqual({ kind: "refused", id: null });
    expect(readMessage(REMINDERS, null)).toEqual({ kind: "refused", id: null });
  });

  it("refuses arguments too long for a window", () => {
    expect(readMessage(REMINDERS, call("reminders.list", { arguments: { text: "a".repeat(20_000) } }))).toEqual({
      kind: "refused",
      id: 1,
    });
  });
});

describe("runCommand", () => {
  it("sets the plugin's id itself, whatever the page said", () => {
    const message = readMessage(REMINDERS, call("reminders.done", { pluginId: "jarvis.files", arguments: { id: "r1" } }));
    expect(message.kind).toBe("call");
    if (message.kind !== "call") return;
    expect(runCommand("jarvis.reminders", message.request)).toEqual({
      type: "tool.run",
      pluginId: "jarvis.reminders",
      tool: "reminders.done",
      arguments: { id: "r1" },
      label: "Lister les rappels",
    });
  });
});

function toolCall(id: string, pluginId: string, tool: string): ToolCall {
  return { id, pluginId, tool, arguments: {}, decision: null, summary: null } as unknown as ToolCall;
}

function envelope(event: EventEnvelope["event"], turnId: string | null = "t1"): EventEnvelope {
  return { seq: 1n, tsMs: 0n, turnId, event } as unknown as EventEnvelope;
}

function result(callId: string, text: string, outcome: ToolResult["outcome"] = "done"): ToolResult {
  return { callId, content: [{ type: "text", text }], outcome, undo: null };
}

/** The events of a turn that runs `tool` of `pluginId` and ends `status`. */
function turn(turnId: string, pluginId: string, tool: string, text: string, status = "done"): EventEnvelope[] {
  const callId = `${turnId}.1`;
  return [
    envelope({ type: "turn.started", lang: "fr", input: { type: "action", pluginId, text: "" } } as never, turnId),
    envelope({ type: "tool.call", call: toolCall(callId, pluginId, tool) }, turnId),
    envelope({ type: "tool.result", result: result(callId, text), durationMs: null }, turnId),
    envelope({ type: "turn.ended", status, latency: {} as never, error: null } as never, turnId),
  ];
}

/** A window's host on a core that answers each command with `answer`. */
function host(answer: (command: Command) => Promise<CommandOutcome> | CommandOutcome) {
  const posted: ToPage[] = [];
  const sent: Command[] = [];
  const window = new WindowHost(REMINDERS, async (command) => {
    sent.push(command);
    return await answer(command);
  }, (message) => posted.push(message));
  return { window, posted, sent };
}

describe("WindowHost", () => {
  it("answers a read the core ran unseen with its text, and no word of a change", async () => {
    const { window, posted, sent } = host(() => ({ status: "tool_answered", result: result("x.1", "- r1: « Pain »") }));
    await window.onPage(call("reminders.list"));
    expect(sent).toEqual([
      { type: "tool.run", pluginId: "jarvis.reminders", tool: "reminders.list", arguments: {}, label: "Lister les rappels" },
    ]);
    expect(posted).toEqual([{ type: "result", id: 1, outcome: "done", text: "- r1: « Pain »" }]);
  });

  it("answers a change when its turn ended, and says the data changed", async () => {
    const { window, posted } = host(() => ({ status: "turn_started", turnId: "t2" }));
    await window.onPage(call("reminders.done", { id: 2, label: "Fait" }));
    expect(posted).toEqual([]);
    for (const event of turn("t2", "jarvis.reminders", "reminders.done", "Reminder done.")) window.onEvent(event);
    expect(posted).toEqual([{ type: "changed" }, { type: "result", id: 2, outcome: "done", text: "Reminder done." }]);
  });

  it("keeps the end of a turn that came ahead of the answer naming it", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { window, posted } = host(() => new Promise((resolve) => (answer = resolve)));
    const asked = window.onPage(call("reminders.done", { id: 2 }));
    for (const event of turn("t2", "jarvis.reminders", "reminders.done", "Reminder done.")) window.onEvent(event);
    expect(posted).toEqual([{ type: "changed" }]);
    answer({ status: "turn_started", turnId: "t2" });
    await asked;
    expect(posted).toEqual([{ type: "changed" }, { type: "result", id: 2, outcome: "done", text: "Reminder done." }]);
  });

  it("says a call failed, was refused or was interrupted", async () => {
    const rejected = host(() => ({ status: "rejected", error: { code: "unavailable" } }) as CommandOutcome);
    await rejected.window.onPage(call("reminders.list"));
    expect(rejected.posted).toEqual([{ type: "result", id: 1, outcome: "refused", text: "" }]);

    vi.spyOn(console, "warn").mockImplementation(() => {});
    const lost = host(() => Promise.reject(new Error("no core")));
    await lost.window.onPage(call("reminders.list"));
    expect(lost.posted).toEqual([{ type: "result", id: 1, outcome: "failed", text: "" }]);

    const interrupted = host(() => ({ status: "turn_started", turnId: "t3" }));
    await interrupted.window.onPage(call("reminders.done"));
    interrupted.window.onEvent(envelope({ type: "turn.ended", status: "interrupted", latency: {} as never, error: null } as never, "t3"));
    expect(interrupted.posted).toEqual([{ type: "result", id: 1, outcome: "cancelled", text: "" }]);

    const failed = host(() => ({ status: "turn_started", turnId: "t4" }));
    await failed.window.onPage(call("reminders.done"));
    failed.window.onEvent(envelope({ type: "turn.ended", status: "failed", latency: {} as never, error: "x" } as never, "t4"));
    expect(failed.posted).toEqual([{ type: "result", id: 1, outcome: "failed", text: "" }]);
  });

  it("refuses another plugin's tool without asking the core", async () => {
    const { window, posted, sent } = host(() => ({ status: "accepted" }));
    await window.onPage(call("files.delete", { id: 7 }));
    expect(sent).toEqual([]);
    expect(posted).toEqual([{ type: "result", id: 7, outcome: "refused", text: "" }]);
  });

  it("refuses a call past the calls a window may wait for, and an id already waiting", async () => {
    const { window, posted } = host(() => new Promise(() => {}));
    for (let id = 1; id <= 8; id += 1) void window.onPage(call("reminders.list", { id }));
    await window.onPage(call("reminders.list", { id: 9 }));
    await window.onPage(call("reminders.list", { id: 1 }));
    expect(posted).toEqual([
      { type: "result", id: 9, outcome: "refused", text: "" },
      { type: "result", id: 1, outcome: "refused", text: "" },
    ]);
  });

  it("says the data changed after a change made by voice or a ring, never after a read or another plugin's call", () => {
    const { window, posted } = host(() => ({ status: "accepted" }));
    for (const event of turn("v1", "jarvis.reminders", "reminders.list", "- r1")) window.onEvent(event);
    for (const event of turn("v2", "jarvis.files", "reminders.done", "x")) window.onEvent(event);
    window.onEvent(envelope({ type: "turn.delta", text: "secret" } as never));
    expect(posted).toEqual([]);
    for (const event of turn("v3", "jarvis.reminders", "reminders.done", "Reminder done.")) window.onEvent(event);
    window.onEvent(envelope({ type: "notice", notice: { pluginId: "jarvis.reminders" } } as never, null));
    window.onEvent(envelope({ type: "notice", notice: { pluginId: "jarvis.mail" } } as never, null));
    window.onEvent(envelope({ type: "plugin.state", pluginId: "jarvis.reminders", state: { status: "running" } }, null));
    expect(posted).toEqual([{ type: "changed" }, { type: "changed" }, { type: "changed" }]);
  });

  it("cancels a read at once and drops its late answer", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { window, posted, sent } = host(() => new Promise((resolve) => (answer = resolve)));
    const asked = window.onPage(call("reminders.list"));
    await window.onPage({ type: "cancel", id: 1 });
    answer({ status: "tool_answered", result: result("x.1", "- r1") });
    await asked;
    expect(posted).toEqual([{ type: "result", id: 1, outcome: "cancelled", text: "" }]);
    expect(sent).toHaveLength(1);
  });

  it("interrupts the turn of a cancelled change, even one the core had not named yet", async () => {
    const named = host((command) =>
      command.type === "tool.run" ? { status: "turn_started", turnId: "t5" } : { status: "accepted" },
    );
    await named.window.onPage(call("reminders.done"));
    await named.window.onPage({ type: "cancel", id: 1 });
    expect(named.sent.at(-1)).toEqual({ type: "turn.interrupt", turnId: "t5" });
    expect(named.posted).toEqual([{ type: "result", id: 1, outcome: "cancelled", text: "" }]);
    for (const event of turn("t5", "jarvis.reminders", "reminders.done", "")) named.window.onEvent(event);
    expect(named.posted.filter((message) => message.type === "result")).toHaveLength(1);

    let answer: (outcome: CommandOutcome) => void = () => {};
    const unnamed = host((command) =>
      command.type === "tool.run" ? new Promise((resolve) => (answer = resolve)) : { status: "accepted" },
    );
    const asked = unnamed.window.onPage(call("reminders.done"));
    await unnamed.window.onPage({ type: "cancel", id: 1 });
    answer({ status: "turn_started", turnId: "t6" });
    await asked;
    expect(unnamed.sent.at(-1)).toEqual({ type: "turn.interrupt", turnId: "t6" });
  });

  it("posts nothing once the window closed", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const { window, posted } = host(() => new Promise((resolve) => (answer = resolve)));
    const asked = window.onPage(call("reminders.list"));
    window.close();
    answer({ status: "tool_answered", result: result("x.1", "- r1") });
    await asked;
    for (const event of turn("v1", "jarvis.reminders", "reminders.done", "")) window.onEvent(event);
    expect(posted).toEqual([]);
  });
});

describe("pageUrl", () => {
  it("serves the page under its plugin's id, as each system's webview names the scheme", () => {
    expect(pageUrl(REMINDERS, "windows")).toBe("http://jarvis-plugin.localhost/jarvis.reminders/index.html");
    expect(pageUrl(REMINDERS, "linux")).toBe("jarvis-plugin://localhost/jarvis.reminders/index.html");
  });

  it("gives no address to a plugin without a window", () => {
    expect(pageUrl(plugin("jarvis.web", [], null), "windows")).toBeNull();
  });
});

describe("lookOf", () => {
  it("gives the page every token its sheet reads", () => {
    const read = new Set([...KIT.matchAll(/var\((--[a-z0-9-]+)\)/g)].map((match) => match[1]));
    const sent = new Set<string>(THEME_TOKENS);
    expect([...read].filter((token) => !sent.has(token))).toEqual([]);
  });

  it("keeps room under the last control for its focus ring", () => {
    expect(KIT).toMatch(/\nbody \{[^}]*padding-bottom: var\(--space-4\);/);
  });

  it("gives the page the frame's colour scheme, the sheet and the fonts it names", () => {
    const element = document.createElement("div");
    element.style.setProperty("color-scheme", "light");
    element.style.setProperty("--color-accent", "#075e7a");
    document.body.append(element);
    const look = lookOf(element);
    expect(look.colorScheme).toBe("light");
    expect(look.theme["--color-accent"]).toBe("#075e7a");
    expect(look.style).toBe(KIT);
    expect(look.fonts.map(({ family, weight }) => `${family} ${weight}`)).toEqual([
      "Saira 400",
      "Saira Condensed 500",
      "Saira Condensed 600",
    ]);
    // A woff2 file starts with its signature, `wOF2`.
    for (const font of look.fonts) expect(new TextDecoder().decode(font.data.slice(0, 4))).toBe("wOF2");
    element.remove();
  });
});

describe("isReady", () => {
  it("hears the page say it took the look, and nothing else", () => {
    expect(isReady({ type: "ready" })).toBe(true);
    expect(isReady({ type: "call" })).toBe(false);
    expect(isReady("ready")).toBe(false);
    expect(isReady(null)).toBe(false);
  });
});

describe("placeOf", () => {
  it("reads a place of the HUD a page may open, and nothing else", () => {
    expect(placeOf({ type: "open", place: "privacy" })).toBe("privacy");
    expect(placeOf({ type: "open", place: "models" })).toBeNull();
    expect(placeOf({ type: "open" })).toBeNull();
    expect(placeOf({ type: "call", place: "privacy" })).toBeNull();
    expect(placeOf(null)).toBeNull();
  });
});

describe("heightOf and isClose", () => {
  it("reads a height a page could have, and no other", () => {
    expect(heightOf({ type: "height", height: 240 })).toBe(240);
    for (const height of [0, -1, Number.NaN, Number.POSITIVE_INFINITY, 1e9, "240", undefined]) {
      expect(heightOf({ type: "height", height })).toBeNull();
    }
    expect(heightOf({ type: "ready", height: 240 })).toBeNull();
    expect(heightOf(null)).toBeNull();
  });

  it("knows the message that asks to close", () => {
    expect(isClose({ type: "close" })).toBe(true);
    expect(isClose({ type: "cancel" })).toBe(false);
    expect(isClose("close")).toBe(false);
  });
});

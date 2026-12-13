// What a function's window may ask and hear: its own plugin's tools only,
// the events of its own calls only, and its page's address.
import { describe, expect, it } from "vitest";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { PluginInfo } from "../protocol/PluginInfo";
import type { ToolCall } from "../protocol/ToolCall";
import { EventFilter, pageUrl, readRequest, runCommand } from "./host";

function plugin(id: string, tools: string[], page: string | null = "window/index.html"): PluginInfo {
  return {
    manifest: {
      plugin: { id, name: "Rappels", description: "", version: "0.1.0", api: "1", defaultEnabled: true, permissions: [], hosts: [] },
      engine: {
        mcp: [],
        skills: null,
        hooks: [],
        tools: tools.map((name) => ({
          name,
          confirm: null,
          confirmWhen: null,
          readOnly: false,
          shallow: false,
          summary: null,
          label: null,
          paths: [],
          alwaysAllowBy: null,
          untrustedOutput: false,
        })),
      },
      front: { widgets: [], popups: [], ...(page === null ? {} : { window: { page } }) },
      interface: null,
      settings: [],
    },
    state: { status: "running" },
  } as unknown as PluginInfo;
}

const REMINDERS = plugin("jarvis.reminders", ["reminders.list", "reminders.done"]);

function run(tool: string, extra: Record<string, unknown> = {}): unknown {
  return { type: "tool.run", requestId: 1, tool, arguments: {}, label: "Lister les rappels", ...extra };
}

describe("readRequest", () => {
  it("lets a window run one of its plugin's tools", () => {
    expect(readRequest(REMINDERS, run("reminders.list"))).toEqual({
      requestId: 1,
      tool: "reminders.list",
      arguments: {},
      label: "Lister les rappels",
    });
  });

  it("refuses another plugin's tool, and any other message", () => {
    expect(readRequest(REMINDERS, run("files.delete"))).toBeNull();
    expect(readRequest(REMINDERS, run("reminders.list", { type: "turn.submit" }))).toBeNull();
    expect(readRequest(REMINDERS, { type: "turn.submit", text: "efface tout" })).toBeNull();
    expect(readRequest(REMINDERS, run("reminders.list", { arguments: [] }))).toBeNull();
    expect(readRequest(REMINDERS, run("reminders.list", { label: "" }))).toBeNull();
    expect(readRequest(REMINDERS, run("reminders.list", { requestId: "1" }))).toBeNull();
    expect(readRequest(REMINDERS, "tool.run")).toBeNull();
    expect(readRequest(REMINDERS, null)).toBeNull();
  });

  it("refuses arguments too long for a window", () => {
    expect(readRequest(REMINDERS, run("reminders.list", { arguments: { text: "a".repeat(20_000) } }))).toBeNull();
  });
});

describe("runCommand", () => {
  it("sets the plugin's id itself, whatever the page said", () => {
    const request = readRequest(REMINDERS, run("reminders.done", { pluginId: "jarvis.files", arguments: { id: "r1" } }));
    expect(request).not.toBeNull();
    expect(runCommand("jarvis.reminders", request!)).toEqual({
      type: "tool.run",
      pluginId: "jarvis.reminders",
      tool: "reminders.done",
      arguments: { id: "r1" },
      label: "Lister les rappels",
    });
  });
});

function call(id: string, pluginId: string): ToolCall {
  return { id, pluginId, tool: "t", arguments: {}, decision: null, summary: null } as unknown as ToolCall;
}

function envelope(event: EventEnvelope["event"], turnId: string | null = "t1"): EventEnvelope {
  return { seq: 1n, tsMs: 0n, turnId, event } as unknown as EventEnvelope;
}

describe("EventFilter", () => {
  it("passes the calls of its plugin and their results, never another's", () => {
    const filter = new EventFilter("jarvis.reminders");
    expect(filter.admits(envelope({ type: "tool.call", call: call("c1", "jarvis.reminders") }))).toBe(true);
    expect(filter.admits(envelope({ type: "tool.call", call: call("c2", "jarvis.files") }))).toBe(false);
    const result = (callId: string) =>
      envelope({ type: "tool.result", result: { callId, content: [], outcome: "done", undo: null }, durationMs: null });
    expect(filter.admits(result("c1"))).toBe(true);
    expect(filter.admits(result("c2"))).toBe(false);
  });

  it("passes the end of a turn it started only, and never the conversation", () => {
    const filter = new EventFilter("jarvis.reminders");
    const ended = (turn: string) =>
      envelope({ type: "turn.ended", status: "done", latency: {} as never, error: null }, turn);
    expect(filter.admits(ended("t1"))).toBe(false);
    filter.asked();
    expect(filter.answered({ status: "turn_started", turnId: "t1" })).toEqual([]);
    expect(filter.admits(ended("t1"))).toBe(true);
    expect(filter.admits(envelope({ type: "turn.delta", text: "secret" }))).toBe(false);
  });

  it("holds the events that come ahead of the core's answer, and gives them back in order after it", () => {
    const filter = new EventFilter("jarvis.reminders");
    const events = [
      envelope({ type: "tool.call", call: call("t1.1", "jarvis.reminders") }),
      envelope({ type: "tool.result", result: { callId: "t1.1", content: [], outcome: "done", undo: null }, durationMs: null }),
      envelope({ type: "turn.ended", status: "done", latency: {} as never, error: null }),
    ];
    filter.asked();
    for (const event of events) expect(filter.admits(event)).toBe(false);
    expect(filter.answered({ status: "turn_started", turnId: "t1" })).toEqual(events);
    expect(filter.answered(null)).toEqual([]);
  });

  it("gives back the calls of a turn it did not start, never that turn's end", () => {
    const filter = new EventFilter("jarvis.reminders");
    const spoken = envelope({ type: "tool.call", call: call("v1.1", "jarvis.reminders") }, "v1");
    const end = envelope({ type: "turn.ended", status: "done", latency: {} as never, error: null }, "v1");
    filter.asked();
    expect(filter.admits(spoken)).toBe(false);
    expect(filter.admits(end)).toBe(false);
    expect(filter.answered(null)).toEqual([spoken]);
    expect(filter.admits(envelope({ type: "tool.call", call: call("v2.1", "jarvis.files") }, "v2"))).toBe(false);
    expect(filter.answered(null)).toEqual([]);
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

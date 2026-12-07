// The full screen's edges (JAR-145): the clock, the telemetry, the model's
// line, the chips and the tagline's rule.
import { describe, expect, it } from "vitest";
import type { PluginInfo } from "../../protocol/PluginInfo";
import type { PluginPermission } from "../../protocol/PluginPermission";
import type { ToolCall } from "../../protocol/ToolCall";
import { emptyAnswer } from "../../stores/answer";
import type { Telemetry, TurnView } from "../../stores/hud";
import { formatClock, untilNextMinute } from "./clock";
import { activeFunction, functionChips, loadPlugins, reachingOut, unlisted } from "./functions";
import { modelLine } from "./model";
import { UNKNOWN, formatTelemetry } from "./telemetry";

/** French groups thousands with a narrow no-break space. */
const strip = (text: string) => text.replace(/[  ]/g, " ");

describe("formatClock", () => {
  it("writes the mockup's time and date in French, the day capitalized", () => {
    const at = new Date(2026, 11, 1, 9, 42, 30).getTime();
    expect(formatClock(at, "fr")).toEqual({ time: "09:42", date: "Mardi 1 décembre", datetime: "2026-12-01T09:42" });
  });

  it("writes them in English when Jarvis speaks English", () => {
    const at = new Date(2026, 11, 1, 21, 5).getTime();
    expect(formatClock(at, "en")).toMatchObject({ time: "21:05", date: "Tuesday, December 1" });
  });

  it("wakes at the next minute", () => {
    expect(untilNextMinute(60_000 * 7 + 15_000)).toBe(45_000);
    expect(untilNextMinute(60_000 * 7)).toBe(60_000);
  });
});

function tick(fields: Partial<Telemetry> = {}): Telemetry {
  return {
    vramUsedMib: 14_541,
    vramTotalMib: 24_576,
    gpuPercent: null,
    tokensPerSecond: 38,
    lastFirstWordMs: null,
    contextUsedTokens: 19_000,
    contextMaxTokens: 32_768,
    ...fields,
  };
}

describe("formatTelemetry", () => {
  it("writes the mockup's figures, in GB and grouped tokens", () => {
    const shown = formatTelemetry(tick(), "fr");
    expect(strip(shown.memory)).toBe("14,2 / 24 Go");
    expect(shown.speed).toBe("38 tokens/s");
    expect(strip(shown.context)).toBe("19 000 / 32 768");
  });

  it("shows an unknown value as a dash, never as 0", () => {
    const shown = formatTelemetry(tick({ vramUsedMib: null, tokensPerSecond: null }), "fr");
    expect(shown.memory).toBe(`${UNKNOWN} / 24 Go`);
    expect(shown.speed).toBe(UNKNOWN);
    const none = formatTelemetry(tick({ vramUsedMib: null, vramTotalMib: null }), "fr");
    expect(none.memory).toBe(UNKNOWN);
  });

  it("knows nothing before the first tick", () => {
    expect(formatTelemetry(null, "fr")).toEqual({ memory: UNKNOWN, speed: UNKNOWN, context: UNKNOWN });
  });

  it("keeps a real 0 as 0", () => {
    expect(formatTelemetry(tick({ tokensPerSecond: 0, contextUsedTokens: 0 }), "fr").speed).toBe("0 tokens/s");
  });
});

describe("modelLine", () => {
  it("says nothing while the model is ready or before the core said anything", () => {
    expect(modelLine(null)).toBeNull();
    expect(modelLine({ state: "ready" })).toBeNull();
  });

  it("names a start, a download with its share, and a failure with its reason", () => {
    expect(modelLine({ state: "starting" })).toMatchObject({ state: "starting", tone: "working" });
    expect(modelLine({ state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: 3 })).toMatchObject({
      percent: 33,
    });
    expect(modelLine({ state: "downloading", file: "m.gguf", doneBytes: 5, totalBytes: null })?.percent).toBeNull();
    expect(modelLine({ state: "down", reason: "exited" })).toMatchObject({ tone: "danger", reason: "exited" });
    expect(modelLine({ state: "degraded", reason: "slow" })).toMatchObject({ tone: "warning", reason: "slow" });
  });
});

function plugin(id: string, name: string, permissions: PluginPermission[], widgets = 1): PluginInfo {
  return {
    manifest: {
      plugin: { id, name, description: "", version: "0.1.0", api: "1", defaultEnabled: true, permissions, hosts: [] },
      engine: null,
      front: {
        widgets: Array.from({ length: widgets }, (_, i) => ({
          id: `w${i}`,
          entry: "w.js",
          slot: "panel.left" as const,
          events: [],
          commands: [],
        })),
      },
      interface: null,
      settings: [],
    },
    state: { status: "running" },
  };
}

const WEB = plugin("jarvis.web", "Web", ["network"]);
const FILES = plugin("jarvis.files", "Fichiers", ["files"]);
const REMINDERS = plugin("jarvis.reminders", "Rappels", ["notify"], 0);

describe("functionChips", () => {
  it("lists the plugins with a widget, in the core's order", () => {
    expect(functionChips([WEB, REMINDERS, FILES], {})).toEqual([
      { id: "jarvis.web", name: "Web" },
      { id: "jarvis.files", name: "Fichiers" },
    ]);
  });

  it("follows `plugin.state`: a plugin turned off or failed loses its chip", () => {
    expect(functionChips([WEB, FILES], { "jarvis.web": { status: "disabled" } })).toEqual([
      { id: "jarvis.files", name: "Fichiers" },
    ]);
    expect(functionChips([WEB], { "jarvis.web": { status: "failed", reason: "x" } })).toEqual([]);
    expect(functionChips([WEB], { "jarvis.web": { status: "restarting", attempt: 1 } })).toHaveLength(1);
  });
});

describe("reachingOut", () => {
  it("names the plugins on that may reach the Internet", () => {
    expect(reachingOut([WEB, FILES], {})).toEqual(["Web"]);
    expect(reachingOut([WEB, FILES], { "jarvis.web": { status: "disabled" } })).toEqual([]);
  });

  it("cannot tell when the list is unknown, or a plugin it does not list runs", () => {
    expect(reachingOut(null, {})).toBeNull();
    expect(reachingOut([FILES], { "jarvis.web": { status: "running" } })).toBeNull();
    expect(reachingOut([FILES], { "jarvis.web": { status: "disabled" } })).toEqual([]);
  });
});

describe("unlisted", () => {
  it("names the plugins `plugin.state` gave and `plugin.list` did not", () => {
    expect(unlisted([FILES], { "jarvis.web": { status: "running" }, "jarvis.files": { status: "running" } })).toEqual([
      "jarvis.web",
    ]);
  });
});

function call(pluginId: string): ToolCall {
  return { id: `c-${pluginId}`, pluginId, tool: "t", arguments: null, decision: null, summary: null };
}

function turn(status: TurnView["status"], pluginIds: (string | null)[]): TurnView {
  return {
    id: "turn-1",
    input: { source: "text", text: "x" },
    text: "",
    answer: emptyAnswer(),
    status,
    working: false,
    activity: "none",
    startedAtMs: 0,
    endedAtMs: null,
    latency: null,
    firstWordMs: null,
    error: null,
    plan: null,
    steps: pluginIds.map((p, i) => ({
      id: `s${i}`,
      summary: "",
      call: p === null ? null : call(p),
      progress: null,
      result: null,
      startedAtMs: null,
      endedAtMs: null,
      refused: false,
    })),
    permission: null,
    permissionAtMs: null,
    decision: null,
    decidedAtMs: null,
  };
}

describe("activeFunction", () => {
  it("is the plugin of the turn's last call while the turn runs or waits", () => {
    expect(activeFunction(turn("running", ["jarvis.files", "jarvis.web", null]))).toBe("jarvis.web");
    expect(activeFunction(turn("waiting_permission", ["jarvis.files"]))).toBe("jarvis.files");
  });

  it("is none without a call, and once the turn ended", () => {
    expect(activeFunction(null)).toBeNull();
    expect(activeFunction(turn("running", [null]))).toBeNull();
    expect(activeFunction(turn("done", ["jarvis.web"]))).toBeNull();
  });
});

describe("loadPlugins", () => {
  it("reads the core's list", async () => {
    await expect(loadPlugins(async () => ({ status: "plugins", plugins: [WEB] }))).resolves.toEqual([WEB]);
  });

  it("gives none when the core has no plugin host", async () => {
    const refused = async () =>
      ({ status: "rejected", error: { code: "unavailable", command: "plugin.list" } }) as const;
    await expect(loadPlugins(refused)).resolves.toEqual([]);
  });

  it("knows nothing when the core refuses otherwise or cannot be reached", async () => {
    const refused = async () => ({ status: "rejected", error: { code: "history_unavailable" } }) as const;
    await expect(loadPlugins(refused)).resolves.toBeNull();
    await expect(loadPlugins(() => Promise.reject(new Error("no core")))).resolves.toBeNull();
  });
});

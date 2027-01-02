// The full screen's edges: the clock, the telemetry, the model's
// line and the chips.
import { describe, expect, it } from "vitest";
import type { PluginInfo } from "../../protocol/PluginInfo";
import type { PluginPermission } from "../../protocol/PluginPermission";
import type { ToolCall } from "../../protocol/ToolCall";
import { emptyAnswer } from "../../stores/answer";
import type { Telemetry, TurnView } from "../../stores/hud";
import { formatClock, untilNextMinute } from "./clock";
import { creditUrls, nextLineExpiry, visibleLines } from "./home";
import { activeFunction, functionEntries, loadPlugins, unlisted } from "./functions";
import { modelLine } from "./model";
import { UNKNOWN, formatTelemetry, sparkPath } from "./telemetry";

/** French groups thousands with a narrow no-break space. */

describe("visibleLines", () => {
  const line = (source: string, untilMs: number | null): import("../../protocol/HomeEntry").HomeEntry => ({
    source,
    lead: null,
    text: { en: source, fr: source },
    untilMs,
    open: null,
  });

  it("keeps the order sent, drops the hidden and expired sources before taking three", () => {
    const lines = [line("a", null), line("b", 2_000), line("c", 1_000), line("d", null), line("e", null)];
    expect(visibleLines(lines, ["a"], 1_000).map((one) => one.source)).toEqual(["b", "d", "e"]);
    expect(visibleLines(lines, [], 1_000).map((one) => one.source)).toEqual(["a", "b", "d"]);
    expect(visibleLines(lines, [], 3_000).map((one) => one.source)).toEqual(["a", "d", "e"]);
  });

  it("wakes at the next visible line that ends", () => {
    const lines = [line("a", null), line("b", 5_000), line("c", 2_000), line("d", 3_000)];
    expect(nextLineExpiry(1_000, lines)).toBe(2_000);
    expect(nextLineExpiry(1_000, lines, ["c"])).toBe(3_000);
    expect(nextLineExpiry(1_000, [line("a", null), line("b", 1_000)])).toBeNull();
  });

  it("reads the credit link of each manifest that declares one", () => {
    const plugin = (id: string, credit?: { text: { en: string }; url: string }) =>
      ({
        manifest: {
          plugin: { id, name: { en: id }, description: { en: "" }, version: "0.1.0", api: "1", defaultEnabled: true, permissions: [], hosts: [], requires: [] },
          engine: null,
          front: null,
          ...(credit === undefined ? {} : { home: { line: true, credit } }),
          settings: [],
        },
        state: { status: "running" as const },
      }) as unknown as import("../../protocol/PluginInfo").PluginInfo;
    expect(
      creditUrls([
        plugin("jarvis.weather", { text: { en: "Data" }, url: "https://open-meteo.com/" }),
        plugin("jarvis.reminders"),
      ]),
    ).toEqual({ "jarvis.weather": "https://open-meteo.com/" });
  });
});

describe("formatClock", () => {
  it("writes the mockup's time and date in French, the day capitalized", () => {
    const at = new Date(2026, 11, 1, 9, 42, 30).getTime();
    expect(formatClock(at, "fr")).toEqual({ time: "09:42", date: "Mardi 1 décembre", datetime: "2026-12-01T09:42" });
  });

  it("writes them in English when Jarvis speaks English", () => {
    const at = new Date(2026, 11, 1, 21, 5).getTime();
    expect(formatClock(at, "en")).toMatchObject({ time: "21:05", date: "Tuesday 1 December" });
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
    gpuName: null,
    cpuPercent: 11.6,
    online: true,
    tokensPerSecond: 38,
    lastFirstWordMs: null,
    lastFirstTokenMs: 420,
    contextUsedTokens: 19_000,
    contextMaxTokens: 32_768,
    ...fields,
  };
}

describe("formatTelemetry", () => {
  it("writes the mockup's figures, in GB and grouped tokens", () => {
    const shown = formatTelemetry(tick(), "fr");
    expect(shown.speed).toBe("38 jetons/s");
    expect(shown.cpu).toBe("12 %");
    expect(shown.gpu).toBe(UNKNOWN);
  });

  it("shows an unknown value as a dash, never as 0", () => {
    const shown = formatTelemetry(tick({ tokensPerSecond: null }), "fr");
    expect(shown.speed).toBe(UNKNOWN);
    expect(shown.gpu).toBe(UNKNOWN);
  });

  it("knows nothing before the first tick", () => {
    const nothing = formatTelemetry(null, "fr");
    // The three figures of the footer, and only them.
    expect(nothing).toEqual({ cpu: UNKNOWN, gpu: UNKNOWN, speed: UNKNOWN });
  });

  it("keeps a real 0 as 0", () => {
    expect(formatTelemetry(tick({ tokensPerSecond: 0, contextUsedTokens: 0 }), "fr").speed).toBe("0 jetons/s");
  });
});

describe("sparkPath", () => {
  const reading = (atMs: number, cpuPercent: number | null) => ({
    atMs,
    cpuPercent,
    gpuPercent: null,
    tokensPerSecond: null,
  });
  const cpu = (r: { cpuPercent: number | null }) => r.cpuPercent;

  it("puts the newest reading at the right, 100 % at the top", () => {
    const history = [reading(0, 0), reading(1_000, 100)];
    expect(sparkPath(history, cpu, 100)).toBe("M46.7 13.5h0L47.5 0.5");
  });

  it("breaks the line on an unknown value and on a missing tick", () => {
    const history = [reading(0, 50), reading(1_000, null), reading(2_000, 50), reading(30_000, 50)];
    expect(sparkPath(history, cpu, 100).match(/M/g)).toHaveLength(3);
    expect(sparkPath(history, cpu, 100)).not.toContain("L");
  });

  it("draws nothing for values never read", () => {
    expect(sparkPath([reading(0, null)], cpu, 100)).toBe("");
    expect(sparkPath([], cpu, 100)).toBe("");
  });
});

describe("modelLine", () => {
  it("says nothing while the model is ready or before the core said anything", () => {
    expect(modelLine(null)).toBeNull();
    expect(modelLine({ state: "ready" })).toBeNull();
  });

  it("names a start, a download with its share, and a failure with what to do", () => {
    expect(modelLine({ state: "starting" })).toMatchObject({ state: "starting", tone: "working" });
    expect(modelLine({ state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: 3 })).toMatchObject({
      percent: 33,
    });
    expect(modelLine({ state: "downloading", file: "m.gguf", doneBytes: 5, totalBytes: null })?.percent).toBeNull();
    expect(modelLine({ state: "down", reason: "exited" })).toMatchObject({
      tone: "danger",
      hint: "Choisis un autre modèle dans les réglages, ou relance Jarvis.",
    });
    expect(modelLine({ state: "degraded", reason: "slow" })).toMatchObject({ tone: "warning", hint: null });
  });
});

function plugin(id: string, name: string, permissions: PluginPermission[], window = true): PluginInfo {
  return {
    manifest: {
      plugin: {
        id,
        name: { en: name },
        description: { en: "" },
        version: "0.1.0",
        api: "1",
        defaultEnabled: true,
        permissions,
        hosts: [],
        requires: [],
        ...(window ? { icon: "icon.svg" } : {}),
      },
      engine: null,
      front: {
        ...(window ? { window: { page: "window/index.html" } } : {}),
      },
      settings: [],
    },
    state: { status: "running" },
    ...(window ? { iconSvg: "<svg/>" } : {}),
  };
}

const WEB = plugin("jarvis.web", "Web", ["network"]);
const FILES = plugin("jarvis.files", "Fichiers", ["files"]);
const WRITING = plugin("jarvis.writing", "Rédaction", ["notify"], false);

describe("functionEntries", () => {
  it("lists the plugins on that declare a window, in the core's order", () => {
    expect(functionEntries([WEB, WRITING, FILES], {})).toEqual([
      { id: "jarvis.web", name: "Web", icon: "<svg/>" },
      { id: "jarvis.files", name: "Fichiers", icon: "<svg/>" },
    ]);
  });

  it("follows `plugin.state`: a plugin turned on gains its icon, one turned off or failed loses it", () => {
    const off = { ...FILES, state: { status: "disabled" as const } };
    expect(functionEntries([off], {})).toEqual([]);
    expect(functionEntries([off], { "jarvis.files": { status: "starting" } })).toHaveLength(1);
    expect(functionEntries([WEB, FILES], { "jarvis.web": { status: "disabled" } })).toEqual([
      { id: "jarvis.files", name: "Fichiers", icon: "<svg/>" },
    ]);
    expect(functionEntries([WEB], { "jarvis.web": { status: "failed", reason: "x" } })).toEqual([]);
    expect(functionEntries([WEB], { "jarvis.web": { status: "restarting", attempt: 1 } })).toHaveLength(1);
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
    lang: "fr",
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
      durationMs: null,
      shownAtMs: null,
      endedAtMs: null,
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

  it("gives none when no service of the core lists plugins", async () => {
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

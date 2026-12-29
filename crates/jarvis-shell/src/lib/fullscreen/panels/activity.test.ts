import { describe, expect, it } from "vitest";
import type { Event } from "../../protocol/Event";
import type { ToolLabel } from "../../protocol/ToolLabel";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { stateAt } from "../../stores/replayed";
import { seconds } from "../seconds";
import { ROWS_SHOWN, STEPS_SHOWN, activityRows, boxState, type ActivityLine } from "./activity";

const rowsAt = async (atMs?: number) => activityRows((await stateAt("activity_turn", atMs)).turn, "fr");
const brief = (lines: ActivityLine[]) =>
  lines.map((r) => [r.label, r.state, r.durationMs === null ? null : seconds(r.durationMs)]);

const SEARCH: ToolLabel = { en: "Search files", fr: "Chercher des fichiers" };

/** A turn of calls, each `[id, tool, durationMs]` (`null`: still running), events 1 000 ms apart; a `null` label for a tool that declares none. */
function turnOf(calls: [string, string, number | null][], label: ToolLabel | null = SEARCH): TurnView {
  const state = initialState();
  const events: Event[] = [{ type: "turn.started", lang: "fr", input: { source: "text", text: "x" } }];
  for (const [id, tool, durationMs] of calls) {
    events.push({
      type: "tool.call",
      call: { id, pluginId: "jarvis.files", tool, arguments: {}, decision: null, summary: `résumé ${id}`, label: label ?? undefined },
    });
    if (durationMs !== null) {
      events.push({ type: "tool.result", result: { callId: id, content: [], outcome: "done", undo: null }, durationMs });
    }
  }
  events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: 1_000 * (i + 1), turnId: "turn-1", event }));
  return state.turn as TurnView;
}

describe("the Activity panel's rows", () => {
  it("are empty with no turn, or a turn with no step", async () => {
    expect(activityRows(null)).toEqual({ rows: [], earlier: 0, shownAtMs: null });
    expect((await rowsAt(400)).rows).toEqual([]);
  });

  it("name each step as the core did, with its duration once it ended, the reads of one tool in one box", async () => {
    const { rows } = await rowsAt(1_300);
    expect(brief(rows)).toEqual([
      ["État du dernier build", "done", "0,4 s"],
      // The box runs while one of its calls does.
      ["Lire un fichier", "running", null],
    ]);
    expect(brief(rows[1].steps)).toEqual([
      // A failed call shows as one.
      ["Lire logs/ci.log", "failed", "0,2 s"],
      ["Lire logs/test.log", "running", null],
    ]);
  });

  it("show how long each tool ran as the core timed it, none under a tenth of a second", () => {
    const state = initialState();
    const call = (id: string) => ({ id, pluginId: "jarvis.files", tool: "files.search", arguments: {}, decision: null, summary: id });
    const result = (callId: string, durationMs: number | null): Event => ({
      type: "tool.result",
      result: { callId, content: [], outcome: "done", undo: null },
      durationMs,
    });
    const events: Event[] = [
      { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } },
      { type: "tool.call", call: call("long") },
      result("long", 1_200),
      { type: "tool.call", call: call("instant") },
      result("instant", 40),
    ];
    // Received together, at one same `tsMs`: the durations still come from the core.
    events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: 5_000, turnId: "turn-1", event }));
    expect(brief(activityRows(state.turn).rows)).toEqual([
      ["long", "done", "1,2 s"],
      ["instant", "done", null],
    ]);
  });

  it("name a step by its tool's label in the settings' language, English by default", async () => {
    const turn = (await stateAt("activity_turn")).turn as TurnView;
    turn.steps[0].label = { en: "Read the build", fr: "Lire le build" };
    const first = (language?: "fr" | "en" | null) => activityRows(turn, language).rows[0].label;
    expect(first("fr")).toBe("Lire le build");
    expect(first("en")).toBe("Read the build");
    expect(first(null)).toBe("Read the build");
    // A tool with no label keeps the core's words for the step.
    expect(activityRows(turn, "en").rows.at(-1)?.label).toBe("Lancer npm test");
  });

  it("show the step its card asks about as waiting for the user", async () => {
    expect(brief((await rowsAt(3_000)).rows).at(-1)).toEqual(["Lancer npm test", "waiting", null]);
  });

  it("follow the step once allowed: running with its progress, then done", async () => {
    const running = (await rowsAt(6_000)).rows.at(-1);
    expect(running?.state).toBe("running");
    expect(running?.progress).toEqual({ done: 12, total: 40 });
    const done = (await rowsAt()).rows.at(-1);
    expect(done?.state).toBe("done");
    expect(done?.durationMs).toBe(2_300);
    expect(done?.progress).toBeNull();
  });

  it("show a step whose result says refused as refused", async () => {
    const turn = (await stateAt("activity_turn", 3_000)).turn as TurnView;
    turn.steps.at(-1)!.result = { callId: turn.steps.at(-1)!.id, content: [], outcome: "refused", undo: null };
    expect(activityRows(turn).rows.at(-1)?.state).toBe("refused");
  });

  it("tell a step stopped by its turn's end from one never run", async () => {
    const turn = (await stateAt("activity_turn", 3_000)).turn as TurnView;
    turn.status = "interrupted";
    turn.permission = null;
    turn.steps[2].result = null;
    const { rows } = activityRows(turn);
    expect(rows.map((r) => r.state)).toEqual(["done", "failed", "skipped"]);
    expect(rows[1].steps.map((s) => s.state)).toEqual(["failed", "stopped"]);
  });

  it("keep the latest lines and count the steps before them", async () => {
    const turn = (await stateAt("activity_turn")).turn as TurnView;
    for (let i = 0; i < 4; i++) turn.steps.unshift({ ...turn.steps[0], id: `extra-${i}` });
    const { rows, earlier } = activityRows(turn);
    // npm test, the box of two reads (its head and two lines), the build, one extra.
    expect(rows.map((r) => r.id)).toEqual(["extra-0", "call-a1", "call-a2", "call-a4"]);
    expect(rows.reduce((lines, r) => lines + 1 + r.steps.length, 0)).toBe(ROWS_SHOWN);
    expect(earlier).toBe(3);
  });
});

describe("a box of calls", () => {
  it("opens with a tool's second call in a row and keeps its first call's id as it grows", async () => {
    const one = (await rowsAt(1_200)).rows;
    expect(one.map((r) => [r.id, r.label, r.steps.length])).toEqual([
      ["call-a1", "État du dernier build", 0],
      ["call-a2", "Lire un fichier", 0],
    ]);
    const two = (await rowsAt(1_300)).rows;
    expect(two.map((r) => [r.id, r.steps.length])).toEqual([
      ["call-a1", 0],
      ["call-a2", 2],
    ]);
  });

  it("holds only calls of one tool that follow each other, and only tools with a label", () => {
    const apart = turnOf([
      ["a", "files.search", 300],
      ["b", "files.read", 300],
      ["c", "files.search", 300],
    ]);
    expect(activityRows(apart).rows.map((r) => r.steps.length)).toEqual([0, 0, 0]);
    const unnamed = turnOf(
      [
        ["a", "files.search", 300],
        ["b", "files.search", 300],
      ],
      null,
    );
    expect(activityRows(unnamed).rows).toHaveLength(2);
  });

  it("names each call as the core summed it up, and takes their durations together once all ended", () => {
    const { rows } = activityRows(
      turnOf([
        ["a", "files.search", 1_200],
        ["b", "files.search", 300],
      ]),
      "fr",
    );
    expect(brief(rows)).toEqual([["Chercher des fichiers", "done", "1,5 s"]]);
    expect(brief(rows[0].steps)).toEqual([
      ["résumé a", "done", "1,2 s"],
      ["résumé b", "done", "0,3 s"],
    ]);
  });

  it(`lists its latest ${STEPS_SHOWN} calls and counts the earlier ones`, () => {
    const calls = Array.from({ length: STEPS_SHOWN + 2 }, (_, i): [string, string, number] => [`c${i}`, "files.search", 300]);
    const [row] = activityRows(turnOf(calls)).rows;
    expect(row.steps.map((s) => s.id)).toEqual(calls.slice(2).map(([id]) => id));
    expect(row.earlier).toBe(2);
  });

  it("lists its calls from its second call's coming, and changes with each call's end", () => {
    // turn.started at 1 000, a's call at 2 000, its result at 3 000, b's call at 4 000.
    const [row] = activityRows(
      turnOf([
        ["a", "files.search", 300],
        ["b", "files.search", null],
      ]),
    ).rows;
    expect(row.shownAtMs).toBe(2_000);
    expect(row.steps.map((s) => s.shownAtMs)).toEqual([4_000, 4_000]);
    expect(row.steps.map((s) => s.changedAtMs)).toEqual([3_000, 4_000]);
    expect(row.changedAtMs).toBe(4_000);
  });
});

describe("boxState", () => {
  it("waits, runs, or ends as its calls did, a failure first", () => {
    expect(boxState(["done", "waiting"])).toBe("waiting");
    expect(boxState(["planned", "planned"])).toBe("planned");
    expect(boxState(["done", "planned"])).toBe("running");
    expect(boxState(["failed", "running"])).toBe("running");
    expect(boxState(["done", "done"])).toBe("done");
    expect(boxState(["done", "failed"])).toBe("failed");
    expect(boxState(["refused", "done"])).toBe("done");
    expect(boxState(["refused", "stopped"])).toBe("stopped");
    expect(boxState(["refused", "skipped"])).toBe("skipped");
  });
});

describe("the steps' times in the store", () => {
  it("record when the core named each step and when it ended", () => {
    const turn = turnOf([
      ["a", "files.search", 300],
      ["b", "files.search", null],
    ]);
    expect(turn.steps.map((s) => [s.shownAtMs, s.endedAtMs])).toEqual([
      [2_000, 3_000],
      [4_000, null],
    ]);
  });
});

describe("seconds", () => {
  it("writes a duration as the mockup, in French", () => {
    expect(seconds(400)).toBe("0,4 s");
    expect(seconds(2_300)).toBe("2,3 s");
    expect(seconds(0)).toBe("0,0 s");
  });
});

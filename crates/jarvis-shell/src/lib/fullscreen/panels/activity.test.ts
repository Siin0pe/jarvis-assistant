import { describe, expect, it } from "vitest";
import type { Event } from "../../protocol/Event";
import type { ToolLabel } from "../../protocol/ToolLabel";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { stateAt } from "../../stores/replayed";
import { seconds } from "../seconds";
import { STEPS_SHOWN, STEPS_SHOWN_LOW, activityRows, type ActivityLine } from "./activity";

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
    expect(activityRows(null)).toEqual({ rows: [], earlier: 0, later: 0, shownAtMs: null });
    expect((await rowsAt(400)).rows).toEqual([]);
  });

  it("give each step its line, a tool's reads in a row named by what each does", async () => {
    expect(brief((await rowsAt(1_300)).rows)).toEqual([
      ["État du dernier build", "done", "0,4 s"],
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
    expect(activityRows(turn).rows.map((r) => r.state)).toEqual(["done", "failed", "stopped", "skipped"]);
  });

  it(`keep the latest ${STEPS_SHOWN} steps, ${STEPS_SHOWN_LOW} when asked, and count the ones before`, async () => {
    const turn = (await stateAt("activity_turn")).turn as TurnView;
    for (let i = 0; i < 4; i++) turn.steps.unshift({ ...turn.steps[0], id: `extra-${i}` });
    const full = activityRows(turn);
    expect(full.rows.map((r) => r.id)).toEqual(["extra-0", "call-a1", "call-a2", "call-a3", "call-a4"]);
    expect(full.earlier).toBe(3);
    const low = activityRows(turn, "fr", STEPS_SHOWN_LOW);
    expect(low.rows.map((r) => r.id)).toEqual(["call-a2", "call-a3", "call-a4"]);
    expect(low.earlier).toBe(5);
  });
});

describe("a step still to end", () => {
  it("stays listed, the lines starting at it rather than at the latest", () => {
    const done = ["b", "c", "d", "e", "f"].map((id): [string, string, number] => [id, "files.search", 300]);
    const { rows, earlier, later } = activityRows(turnOf([["a", "files.search", null], ...done]));
    expect(rows.map((r) => r.id)).toEqual(["a", "b", "c", "d", "e"]);
    expect([earlier, later]).toEqual([0, 1]);
  });
});

describe("the steps' times", () => {
  it("are kept by the store, and move a line's right column when its step ends", () => {
    const turn = turnOf([
      ["a", "files.search", 300],
      ["b", "files.search", null],
    ]);
    expect(turn.steps.map((s) => [s.shownAtMs, s.endedAtMs])).toEqual([
      [2_000, 3_000],
      [4_000, null],
    ]);
    expect(activityRows(turn).rows.map((r) => r.changedAtMs)).toEqual([3_000, 4_000]);
  });
});

describe("calls of one tool in a row", () => {
  const labels = (turn: TurnView) => activityRows(turn, "fr").rows.map((r) => r.label);

  it("are each named as the core summed them up, once the second one comes", async () => {
    expect((await rowsAt(1_200)).rows.map((r) => r.label)).toEqual(["État du dernier build", "Lire un fichier"]);
    expect(labels(turnOf([["a", "files.search", 300], ["b", "files.search", 300]]))).toEqual(["résumé a", "résumé b"]);
  });

  it("keep their tool's label when another call parts them, or with no label at all", () => {
    const apart = turnOf([
      ["a", "files.search", 300],
      ["b", "files.read", 300],
      ["c", "files.search", 300],
    ]);
    expect(labels(apart)).toEqual(Array(3).fill("Chercher des fichiers"));
    expect(labels(turnOf([["a", "files.search", 300], ["b", "files.search", 300]], null))).toEqual(["résumé a", "résumé b"]);
  });
});

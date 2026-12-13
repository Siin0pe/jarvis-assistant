import { describe, expect, it } from "vitest";
import type { Event } from "../../protocol/Event";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { stateAt } from "../../stores/replayed";
import { seconds } from "../seconds";
import { ROWS_SHOWN, activityRows } from "./activity";

const rowsAt = async (atMs?: number) => activityRows((await stateAt("activity_turn", atMs)).turn);
const brief = (rows: Awaited<ReturnType<typeof rowsAt>>) =>
  rows.rows.map((r) => [r.label, r.state, r.durationMs === null ? null : seconds(r.durationMs)]);

describe("the Activity panel's rows", () => {
  it("are empty with no turn, or a turn with no step", async () => {
    expect(activityRows(null)).toEqual({ rows: [], earlier: 0 });
    expect((await rowsAt(400)).rows).toEqual([]);
  });

  it("name each step as the core did, with its duration once it ended", async () => {
    expect(brief(await rowsAt(1_300))).toEqual([
      ["État du dernier build", "done", "0,4 s"],
      // A failed step shows as one.
      ["Lecture de logs/ci.log", "failed", "0,2 s"],
      ["Lecture de logs/test.log", "running", null],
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
      { type: "turn.started", input: { source: "text", text: "x" } },
      { type: "tool.call", call: call("long") },
      result("long", 1_200),
      { type: "tool.call", call: call("instant") },
      result("instant", 40),
    ];
    // Received together, at one same `tsMs`: the durations still come from the core.
    events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: 5_000, turnId: "turn-1", event }));
    expect(brief(activityRows(state.turn))).toEqual([
      ["long", "done", "1,2 s"],
      ["instant", "done", null],
    ]);
  });

  it("name a step by its tool's label in the settings' language, English by default", async () => {
    const turn = (await stateAt("activity_turn", 1_300)).turn as TurnView;
    turn.steps[0].label = { en: "Read the build", fr: "Lire le build" };
    const first = (language?: "fr" | "en" | null) => activityRows(turn, language).rows[0].label;
    expect(first("fr")).toBe("Lire le build");
    expect(first("en")).toBe("Read the build");
    expect(first(null)).toBe("Read the build");
    // A tool with no label keeps the core's words for the step.
    expect(activityRows(turn, "en").rows[1].label).toBe("Lecture de logs/ci.log");
  });

  it("show the step its card asks about as waiting for the user", async () => {
    const waiting = await rowsAt(3_000);
    expect(brief(waiting).at(-1)).toEqual(["Lancer npm test", "waiting", null]);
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
    const state = await stateAt("activity_turn", 3_000);
    const turn = state.turn as TurnView;
    turn.steps.at(-1)!.result = { callId: turn.steps.at(-1)!.id, content: [], outcome: "refused", undo: null };
    expect(activityRows(turn).rows.at(-1)?.state).toBe("refused");
  });

  it("tell a step stopped by its turn's end from one never run", async () => {
    const state = await stateAt("activity_turn", 3_000);
    const turn = state.turn as TurnView;
    turn.status = "interrupted";
    turn.permission = null;
    turn.steps[2].result = null;
    expect(activityRows(turn).rows.map((r) => r.state)).toEqual(["done", "failed", "stopped", "skipped"]);
  });

  it("keep the latest rows and count the earlier ones", async () => {
    const state = await stateAt("activity_turn");
    const turn = state.turn as TurnView;
    const extra = ROWS_SHOWN + 2 - turn.steps.length;
    for (let i = 0; i < extra; i++) turn.steps.unshift({ ...turn.steps[0], id: `extra-${i}` });
    const { rows, earlier } = activityRows(turn);
    expect(rows).toHaveLength(ROWS_SHOWN);
    expect(earlier).toBe(2);
    expect(rows.at(-1)?.label).toBe("Lancer npm test");
  });
});

describe("seconds", () => {
  it("writes a duration as the mockup, in French", () => {
    expect(seconds(400)).toBe("0,4 s");
    expect(seconds(2_300)).toBe("2,3 s");
    expect(seconds(0)).toBe("0,0 s");
  });
});

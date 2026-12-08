// What a past turn shows: its actions by outcome, never raw arguments.
import { describe, expect, it } from "vitest";
import type { Turn } from "../protocol/Turn";
import { actionsOf, endOf } from "./turns";

const turn = (over: Partial<Turn>): Turn => ({
  id: "t",
  sessionId: "s",
  input: { source: "text", text: "demande" },
  lang: "fr",
  output: "réponse",
  status: "done",
  toolCalls: [],
  toolResults: [],
  latency: null,
  startedAtMs: 0,
  endedAtMs: 1,
  ...over,
});

const call = (id: string, decision: "allow" | "ask" | "deny", summary: string | null = `Faire ${id}`) => ({
  id,
  pluginId: "builtin.files",
  tool: "files.read",
  arguments: { path: "/secret" },
  decision,
  summary,
});

const result = (callId: string, outcome: "done" | "failed" | "refused" = "done") => ({ callId, content: [], outcome, undo: null });

describe("actionsOf", () => {
  it("names each call by its summary and says how it ended", () => {
    const actions = actionsOf(
      turn({
        toolCalls: [call("a", "allow"), call("b", "ask"), call("c", "deny"), call("d", "allow"), call("e", "ask"), call("f", "ask")],
        toolResults: [result("b"), result("a"), result("c", "refused"), result("d", "failed"), result("f", "refused")],
      }),
    );
    expect(actions.map((a) => [a.text, a.outcome])).toEqual([
      ["Faire a", "done"],
      ["Faire b", "agreed"],
      ["Faire c", "refused"],
      ["Faire d", "notDone"],
      ["Faire e", "pending"],
      // The result says it, whatever the call's decision (JAR-216: the core
      // does not record a refused call yet).
      ["Faire f", "refused"],
    ]);
  });

  it("names a call without a summary by its tool, never by its arguments", () => {
    const [action] = actionsOf(turn({ toolCalls: [call("a", "allow", null)], toolResults: [result("a")] }));
    expect(action.text).toBe("Outil « files.read »");
  });
});

describe("endOf", () => {
  it("says nothing of a turn done, and how the others ended", () => {
    expect(endOf(turn({}))).toBeNull();
    expect(endOf(turn({ status: "interrupted" }))).toBe("interrupted");
    expect(endOf(turn({ status: "failed" }))).toBe("failed");
    expect(endOf(turn({ status: "waiting_permission" }))).toBe("running");
  });
});

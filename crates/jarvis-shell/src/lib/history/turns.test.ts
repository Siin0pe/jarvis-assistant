// @vitest-environment happy-dom
// What a past turn shows: its actions by outcome, never raw arguments.
import { setLanguage } from "../language.svelte";
import { describe, expect, it } from "vitest";
import type { Turn } from "../protocol/Turn";
import { texts } from "../texts";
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
      ["Faire d", "failed"],
      ["Faire e", "pending"],
      // The result says it, whatever the call's decision: the core keeps a
      // refused call in its turn.
      ["Faire f", "refused"],
    ]);
  });

  it("names an action that changed something by its receipt, whatever its summary", () => {
    const actions = actionsOf(
      turn({
        toolCalls: [call("a", "allow"), call("b", "ask"), call("c", "allow"), call("d", "allow")],
        toolResults: [
          { ...result("a"), receipt: "Rappel annulé" },
          { ...result("b"), receipt: "Fichier écrit" },
          { ...result("c", "failed"), receipt: "Créer un rappel" },
          result("d"),
        ],
      }),
    );
    expect(actions.map((a) => [a.text, a.receipt, a.outcome])).toEqual([
      ["Rappel annulé", true, "done"],
      ["Fichier écrit", true, "agreed"],
      ["Créer un rappel", true, "failed"],
      ["Faire d", false, "done"],
    ]);
  });

  it("names a call without a summary by its tool's label, never by its arguments nor its identifier", () => {
    const labelled = { ...call("a", "allow", null), label: { en: "Read a file", fr: "Lire un fichier" } };
    const [named] = actionsOf(turn({ toolCalls: [labelled], toolResults: [result("a")] }));
    expect(named.text).toBe("Lire un fichier");
    setLanguage("en");
    expect(actionsOf(turn({ toolCalls: [labelled], toolResults: [result("a")] }))[0].text).toBe("Read a file");
    setLanguage("fr");
    const [bare] = actionsOf(turn({ toolCalls: [call("a", "allow", null)], toolResults: [result("a")] }));
    expect(bare.text).toBe(texts.history.tool);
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

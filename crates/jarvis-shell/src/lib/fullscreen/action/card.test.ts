// What the action's card says (JAR-531): a state per outcome, read from the
// core's receipt, and never a success without one.
import { describe, expect, it } from "vitest";
import type { Event } from "../../protocol/Event";
import type { PlannedCall } from "../../protocol/PlannedCall";
import type { ToolCall } from "../../protocol/ToolCall";
import type { ToolResult } from "../../protocol/ToolResult";
import type { TurnStatus } from "../../protocol/TurnStatus";
import midTurn from "../../protocol/fixtures/feed/snapshot_mid_turn.json";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { HudStore } from "../../stores/hud.svelte";
import type { Snapshot } from "../../stores/source";
import { actionCard } from "./card";

/** The turn after `events`, each at its place in the list × 1,000 ms. */
function turnWith(...events: Event[]): TurnView {
  const state = initialState();
  const started: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "range la facture" } };
  [started, ...events].forEach((event, seq) => apply(state, { seq, tsMs: seq * 1_000, turnId: "t", event }));
  if (state.turn === null) throw new Error("no turn");
  return state.turn;
}

const callOf = (id: string, pluginId: string): ToolCall => ({
  id,
  pluginId,
  tool: "x.do",
  arguments: {},
  decision: null,
  summary: `étape ${id}`,
});

function plan(id: string, { readOnly = false, pluginId = "jarvis.files" } = {}): Extract<Event, { type: "tool.plan" }> {
  const call: PlannedCall = {
    call: callOf(id, pluginId),
    summary: `étape ${id}`,
    readOnly,
    reason: null,
    needsValidation: false,
    value: null,
    folder: null,
    always: "never",
    connection: null,
  };
  return { type: "tool.plan", plan: { id: `p-${id}`, calls: [call], announcement: "", untrustedSources: [] } };
}

const call = (id: string, pluginId = "jarvis.files"): Event => ({ type: "tool.call", call: callOf(id, pluginId) });

const result = (callId: string, outcome: ToolResult["outcome"], receipt?: string): Event => ({
  type: "tool.result",
  result: { callId, content: [], outcome, undo: null, ...(receipt === undefined ? {} : { receipt }) },
  durationMs: 1,
});

const ended = (status: "done" | "interrupted" = "done"): Event => ({
  type: "turn.ended",
  status,
  latency: { firstTokenMs: null, firstWordMs: null, totalMs: 1 },
  error: null,
});

const NAMES: Record<string, string> = { "jarvis.files": "Fichiers", "mcp:gmail": "Gmail" };
const nameOf = (id: string) => (id in NAMES ? { text: NAMES[id] } : null);
const card = (...events: Event[]) => actionCard(turnWith(...events), nameOf);

/** The card of a turn a snapshot holds, its calls with the results given. */
function reloaded(status: TurnStatus, results: ToolResult[], calls: string[]) {
  const store = new HudStore({ now: () => 90_000 });
  const feed = midTurn as unknown as Snapshot;
  const turn = { ...feed.session!.turns.at(-1)!, status, toolCalls: calls.map((id) => callOf(id, "jarvis.files")), toolResults: results };
  const activeTurn = status === "running" ? turn.id : null;
  store.reload({ ...feed, status: { ...feed.status, activeTurn }, tsMs: 90_000, session: { ...feed.session!, turns: [turn] } });
  return actionCard(store.state.turn, nameOf);
}

const resultOf = (event: Event): ToolResult => (event as Extract<Event, { type: "tool.result" }>).result;

describe("the card of a turn a snapshot holds", () => {
  it("is in place, a failure too", () => {
    const done = resultOf(result("a", "done", "Déplacé"));
    expect(reloaded("done", [done], ["a"])).toMatchObject({ name: { text: "Fichiers" }, outcome: "done", openedAtMs: null });
    const failed = resultOf(result("a", "failed", "étape a"));
    expect(reloaded("done", [failed], ["a"])).toMatchObject({ outcome: "failed", openedAtMs: null });
  });

  it("is not an older success when the last call has no result, nor « en cours »: it may only read", () => {
    const done = resultOf(result("a", "done", "un"));
    expect(reloaded("interrupted", [done], ["a", "b"])).toBeNull();
    expect(reloaded("running", [done], ["a", "b"])).toBeNull();
  });
});

describe("the action's card", () => {
  it("is « en cours » from the call to its result", () => {
    expect(card(plan("a"))).toBeNull();
    expect(card(plan("a"), call("a"))).toEqual({
      key: "t/a",
      request: "range la facture",
      lang: "fr",
      name: { text: "Fichiers" },
      text: "étape a",
      outcome: null,
      openedAtMs: 2_000,
    });
  });

  it("is done with the receipt, in the same card", () => {
    const done = card(plan("a"), call("a"), result("a", "done", "Déplacé : facture.pdf"));
    expect(done).toMatchObject({ key: "t/a", text: "Déplacé : facture.pdf", outcome: "done", openedAtMs: 2_000 });
  });

  it("is refused under the name its plan gave, since a refused call never ran", () => {
    const refused = card(plan("a", { pluginId: "mcp:gmail" }), result("a", "refused", "Envoyer le mail"));
    expect(refused).toMatchObject({ name: { text: "Gmail" }, outcome: "refused", openedAtMs: 2_000 });
  });

  it("is failed once the turn ended, not while the model may correct it", () => {
    const failed = [plan("a"), call("a"), result("a", "failed", "étape a")];
    expect(card(...failed)).toBeNull();
    expect(card(...failed, ended())).toMatchObject({ text: "étape a", outcome: "failed", openedAtMs: 4_000 });
    const corrected = card(...failed, plan("b"), call("b"), result("b", "done", "Déplacé"), ended());
    expect(corrected).toMatchObject({ key: "t/b", outcome: "done" });
  });

  it("never says done without a receipt, whatever the outcome", () => {
    expect(card(plan("a"), call("a"), result("a", "done"), ended())).toBeNull();
  });

  it("goes when the turn stops before a result: nothing says how the action ended", () => {
    expect(card(plan("a"), call("a"), ended("interrupted"))).toBeNull();
  });

  it("is not shown for a step that only reads, nor for one no plan announced", () => {
    expect(card(plan("a", { readOnly: true }), call("a"))).toBeNull();
    expect(card(call("a"))).toBeNull();
  });

  it("is the action that runs, then the last one", () => {
    const first = [plan("a"), call("a"), result("a", "done", "un")];
    expect(card(...first, plan("b"), call("b"))).toMatchObject({ key: "t/b", outcome: null });
    expect(card(...first, plan("b"), call("b"), result("b", "done", "deux"))).toMatchObject({ key: "t/b", text: "deux" });
  });

  it("is the second of two actions announced together, done in the same millisecond", () => {
    const both = plan("a");
    both.plan.calls.push(...plan("b").plan.calls);
    const state = initialState();
    const events: Event[] = [
      { type: "turn.started", lang: "fr", input: { source: "text", text: "un rappel et une note" } },
      both,
      call("a"),
      result("a", "done", "un"),
      call("b"),
      result("b", "done", "deux"),
    ];
    events.forEach((event, seq) => apply(state, { seq, tsMs: 1_000, turnId: "t", event }));
    expect(actionCard(state.turn, nameOf)).toMatchObject({ key: "t/b", text: "deux", outcome: "done" });
  });

  it("is the last to end, not the last in the turn: a rule's refusal comes after the planned calls", () => {
    const refused = result("x", "refused", "étape x");
    expect(card(plan("b"), refused, call("b"), result("b", "done", "deux"))).toMatchObject({ key: "t/b", outcome: "done" });
  });

  it("never goes back to an older success once a later action stopped or failed", () => {
    const first = [plan("a"), call("a"), result("a", "done", "un")];
    const second = [plan("b"), call("b")];
    expect(card(...first, ...second, ended("interrupted"))).toBeNull();
    expect(card(...first, ...second, result("b", "failed", "étape b"))).toBeNull();
    // A lookup of an account, a change for the plan, has no receipt: it was no action.
    expect(card(...first, ...second, result("b", "done"))).toMatchObject({ key: "t/a", outcome: "done" });
  });

  it("leaves the screen to a question", () => {
    const asked = plan("b");
    const request: Event = { type: "permission.request", request: { plan: asked.plan, always: "never", spokenYes: true } };
    expect(card(plan("a"), call("a"), result("a", "done", "un"), asked, request)).toBeNull();
  });

  it("is not shown for an owner without a name, not even with an older action instead", () => {
    const known = [plan("a"), call("a"), result("a", "done", "un")];
    const unknown = [plan("b", { pluginId: "x" }), call("b", "x"), result("b", "done", "deux")];
    expect(card(...known, ...unknown)).toBeNull();
    // Refused with no plan before it: the core named no owner.
    expect(card(result("c", "refused", "étape c"))).toBeNull();
  });
});

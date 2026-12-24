import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import { apply, initialState, type TurnView } from "../stores/hud";
import { refusalTexts } from "../texts";
import { decideCommand, interruptCommand, modelNotice, refusal, submitCommand } from "./journey";

/** The turn shown `atMs` after the first event of a fixture written by Rust, or at its end. */
async function turnOf(name: string, atMs = Infinity): Promise<TurnView | null> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  for (const e of events) {
    if (e.tsMs - events[0].tsMs <= atMs) apply(state, e);
  }
  return state.turn;
}

/** `permission_ask` while its card is open. */
const CARD_OPEN_MS = 1_000;

describe("the first journey's commands", () => {
  it("sends what was typed, « oui » included: the core decides what it answers", () => {
    expect(submitCommand("  Bonjour  ")).toEqual({ type: "turn.submit", text: "Bonjour" });
    expect(submitCommand("oui")).toEqual({ type: "turn.submit", text: "oui" });
    expect(submitCommand("   ")).toBeNull();
  });

  it("interrupts only a turn that runs or waits on a card", async () => {
    const waiting = await turnOf("permission_ask", CARD_OPEN_MS);
    expect(waiting?.status).toBe("waiting_permission");
    expect(interruptCommand(waiting)).toEqual({ type: "turn.interrupt", turnId: waiting?.id });
    expect(interruptCommand(await turnOf("interrupted_turn"))).toBeNull();
    expect(interruptCommand(await turnOf("full_turn"))).toBeNull();
    expect(interruptCommand(null)).toBeNull();
  });

  it("answers the open card by its plan", async () => {
    const waiting = await turnOf("permission_ask", CARD_OPEN_MS);
    const planId = waiting?.permission?.plan.id;
    expect(planId).toBeDefined();
    expect(decideCommand(waiting, "deny")).toEqual({
      type: "permission.decide",
      planId,
      decision: "deny",
      rejected: [],
    });
    // Once answered, the card is closed: nothing to send.
    expect(decideCommand(await turnOf("permission_ask"), "allow_once")).toBeNull();
  });
});

describe("what the HUD says of the core's answers", () => {
  it("a model not ready is said, never a silence", () => {
    expect(refusal({ status: "rejected", error: { code: "model_unavailable" } })).toBe(
      refusalTexts.model_unavailable,
    );
    expect(modelNotice({ state: "starting" })).not.toBeNull();
    expect(modelNotice({ state: "down", reason: "crash" })).not.toBeNull();
    expect(modelNotice({ state: "ready" })).toBeNull();
  });

  it("an update being installed is said", () => {
    expect(refusal({ status: "rejected", error: { code: "update_installing" } })).toBe(
      refusalTexts.update_installing,
    );
  });

  it("a « oui » that answers no card says the core's reason", () => {
    const reason = "Je ne t'avais rien demandé.";
    expect(refusal({ status: "rejected", error: { code: "invalid_argument", reason } })).toContain(
      reason,
    );
  });

  it("a command that went through says nothing", () => {
    expect(refusal({ status: "accepted" })).toBeNull();
    expect(refusal({ status: "turn_started", turnId: "t" })).toBeNull();
  });

  it("names an error it has no sentence for", () => {
    expect(refusal({ status: "rejected", error: { code: "history_unavailable" } })).toContain(
      "history_unavailable",
    );
  });
});

// @vitest-environment happy-dom
// The receipts under an answer (ADR-0239): one per action that changed
// something, a tick only on what was done, none for an answer without action.
import { describe, expect, it } from "vitest";
import AnswerPanel from "./fullscreen/answer/AnswerPanel.svelte";
import Answer from "./fullscreen/answer/Answer.svelte";
import { answerSize } from "./fullscreen/answer/size";
import type { Event } from "./protocol/Event";
import type { ToolResult } from "./protocol/ToolResult";
import { receiptsOf } from "./receipts";
import { apply, initialState, type TurnView } from "./stores/hud";
import { render } from "./ui/test/mount";
import ReceiptLine from "./ui/ReceiptLine.svelte";

function turnWith(...events: Event[]): TurnView {
  const state = initialState();
  const started: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "annule le rappel" } };
  [started, ...events].forEach((event, seq) => apply(state, { seq, tsMs: seq, turnId: "t", event }));
  if (state.turn === null) throw new Error("no turn");
  return state.turn;
}

const ended = (callId: string, outcome: ToolResult["outcome"], receipt?: string): Event => ({
  type: "tool.result",
  result: { callId, content: [], outcome, undo: null, ...(receipt === undefined ? {} : { receipt }) },
  durationMs: 1,
});

/** The turn's end, after which a failure shows. */
const over: Event = {
  type: "turn.ended",
  status: "done",
  latency: { firstTokenMs: null, firstWordMs: null, totalMs: 1 },
  error: null,
};

/** A `reminders.create` that ran, then its result. */
const creates = (id: string, summary: string, outcome: ToolResult["outcome"]): Event[] => [
  {
    type: "tool.call",
    call: {
      id,
      pluginId: "jarvis.reminders",
      tool: "reminders.create",
      arguments: {},
      decision: "allow",
      summary,
      label: { en: "Create a reminder", fr: "Créer un rappel" },
    },
  },
  ended(id, outcome, outcome === "done" ? "Rappel créé" : summary),
];

const outcomes = (...events: Event[]) => receiptsOf(turnWith(...events)).map(({ id, outcome }) => [id, outcome]);

const lines = (root: HTMLElement) =>
  [...root.querySelectorAll(".receipts li")].map((li) => li.textContent.replace(/\s+/g, " ").trim());

describe("the receipts of a turn", () => {
  it("are one per action, a tick only on what was done", () => {
    const turn = turnWith(
      ended("a", "done", "Rappel annulé : appeler le garage"),
      ended("b", "refused", "Écrire notes.txt"),
    );
    const root = render(Answer, { turn, clock: { now: () => 100 } });
    expect(lines(root)).toEqual([
      "Rappel annulé : appeler le garage",
      "Écrire notes.txt, refusé",
    ]);
  });

  it("are none for an answer without action, nor for a step that changes nothing", () => {
    const turn = turnWith({ type: "turn.delta", text: "Rappel annulé." }, ended("a", "done"));
    expect(receiptsOf(turn)).toEqual([]);
    expect(render(Answer, { turn, clock: { now: () => 100 } }).querySelector(".receipts li")).toBeNull();
    expect(receiptsOf(null)).toEqual([]);
  });

  it("show before the first word, and take their room in the size of the answer", () => {
    const turn = turnWith(ended("a", "done", "Rappel annulé"));
    expect(turn.text).toBe("");
    expect(lines(render(Answer, { turn, clock: { now: () => 100 } }))).toEqual(["Rappel annulé"]);
    const words = Array.from({ length: 10 }, () => ({ text: "mot" }));
    expect(answerSize(words, undefined, 20)).not.toBe(answerSize(words));
  });

  it("past two, keep the last and count the others, those not done apart", () => {
    const turn = turnWith(
      ended("a", "done", "Un"),
      ended("b", "failed", "Deux"),
      ended("c", "done", "Trois"),
      over,
    );
    expect(lines(render(Answer, { turn, clock: { now: () => 100 } }))).toEqual([
      "Trois",
      "et 2 autres actions, dont 1 en échec ou refusée",
    ]);
    // A short window holds two lines of answer: one is left to the words.
    const short = (shown: TurnView) => lines(render(Answer, { turn: shown, lines: 2, clock: { now: () => 100 } }));
    expect(short(turn)).toEqual(["3 actions, dont 1 en échec ou refusée"]);
    expect(short(turnWith(ended("a", "done", "Un")))).toEqual(["Un"]);
  });

  it("count the line of how the turn ended in the size of the answer", () => {
    const text = "mot ".repeat(50);
    const written = { type: "turn.delta", text } as const;
    const size = (...events: Event[]) =>
      render(Answer, { turn: turnWith(...events), clock: { now: () => 100 } }).querySelector(".answer");
    expect(size(written, over)?.classList.contains("compact")).toBe(false);
    expect(size(written, { ...over, status: "interrupted" })?.classList.contains("compact")).toBe(true);
  });

  it("keep to two lines together, and make the answer open before any word", () => {
    const clamp = (shown: TurnView, height?: number) =>
      render(Answer, { turn: shown, lines: height, clock: { now: () => 100 } })
        .querySelector<HTMLElement>(".receipts")
        ?.style.getPropertyValue("--receipt-lines");
    const one = turnWith(ended("a", "done", "Un"));
    const two = turnWith(ended("a", "done", "Un"), ended("b", "refused", "Deux"));
    expect([clamp(one), clamp(two), clamp(one, 2)]).toEqual(["2", "1", "1"]);
    const root = render(Answer, { turn: two, lines: 2, clock: { now: () => 100 } });
    expect(root.querySelector(".answer")?.classList.contains("openable")).toBe(true);
  });

  it("say nothing of a mistake the model corrected by itself", () => {
    const garage = "Créer le rappel « garage »";
    const corrected = [...creates("a", garage, "failed"), ...creates("b", garage, "failed"), ...creates("c", garage, "done")];
    expect(outcomes(...corrected, over)).toEqual([["c", "done"]]);
    // Not yet corrected: it may be, until the turn ends.
    expect(outcomes(...creates("a", garage, "failed"))).toEqual([]);
    expect(outcomes(...creates("a", garage, "failed"), over)).toEqual([["a", "failed"]]);
  });

  it("keep a failure that no later call on the same object made good", () => {
    const both = [
      ["a", "failed"],
      ["b", "done"],
    ];
    // Another reminder, then two whose summary names none.
    for (const [failed, done] of [
      ["Créer le rappel « garage »", "Créer le rappel « pain »"],
      ["Créer un rappel", "Créer un rappel"],
      ["reminders.create", "reminders.create"],
    ]) {
      expect(outcomes(...creates("a", failed, "failed"), ...creates("b", done, "done"), over)).toEqual(both);
    }
    // Done first, failed after: the failure is the last word.
    const garage = "Créer le rappel « garage »";
    expect(outcomes(...creates("a", garage, "done"), ...creates("b", garage, "failed"), over)).toEqual([
      ["a", "done"],
      ["b", "failed"],
    ]);
  });

  it("keep a step the user refused, even once done", () => {
    const garage = "Créer le rappel « garage »";
    expect(outcomes(...creates("a", garage, "refused"), ...creates("b", garage, "done"))).toEqual([
      ["a", "refused"],
      ["b", "done"],
    ]);
  });

  it("has its live list in the page before the first receipt", () => {
    const root = render(Answer, { turn: turnWith(), clock: { now: () => 100 } });
    expect(root.querySelector(".receipts")?.getAttribute("aria-live")).toBe("polite");
  });

  it("stay in the whole answer's panel", () => {
    const receipts = [{ id: "a", text: "Rappel annulé", outcome: "done" as const }];
    const root = render(AnswerPanel, { request: "annule", text: "C'est fait.", receipts, lang: "fr", onclose: () => undefined });
    expect(lines(root)).toEqual(["Rappel annulé"]);
  });

  it("never tick an action refused, failed or cut short, and tell a reader how it ended", () => {
    for (const outcome of ["refused", "failed", "pending"] as const) {
      const root = render(ReceiptLine, { text: "Créer un rappel", lang: "fr", outcome });
      expect(root.querySelector(".receipt")?.classList.contains("done")).toBe(false);
      expect(root.querySelector(".mark")?.getAttribute("aria-hidden")).toBe("true");
      expect(root.textContent.trim()).not.toMatch(/Créer un rappel$/);
    }
  });
});

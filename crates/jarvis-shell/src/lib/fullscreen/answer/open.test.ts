// @vitest-environment happy-dom
// The answer opened large: under the pointer it lights up, and a click or
// Enter opens it whole in a modal panel under the request, its lines kept,
// closed by Escape.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadFixture } from "../../demo/fixtures";
import type { Event } from "../../protocol/Event";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { texts } from "../../texts";
import { find, render } from "../../ui/test/mount";
import answerSource from "./Answer.svelte?raw";
import panel from "./AnswerPanel.svelte?raw";
import Answer from "./Answer.svelte";
import { liveState } from "./test/live.svelte";

/** The turn at `atMs` after the fixture's first event, and a clock stopped there. */
async function turnAt(name: string, atMs: number): Promise<{ turn: TurnView; clock: { now: () => number } }> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  const now = events[0].tsMs + atMs;
  for (const e of events) if (e.tsMs <= now) apply(state, e);
  if (state.turn === null) throw new Error("no turn");
  return { turn: state.turn, clock: { now: () => now } };
}

/** A turn read aloud, of which the voice has said nothing yet, and what comes next. */
function voicedTurn(): { turn: TurnView; send: (event: Event) => void } {
  const state = liveState();
  let seq = 0;
  const send = (event: Event): void => {
    seq += 1;
    apply(state, { seq, tsMs: seq, turnId: "turn-1", event });
    flushSync();
  };
  send({ type: "voice.output", enabled: true });
  send({ type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } });
  if (state.turn === null) throw new Error("no turn");
  return { turn: state.turn, send };
}

const ended = (status: "done" | "failed"): Event => ({
  type: "turn.ended",
  status,
  latency: { firstTokenMs: null, firstWordMs: null, totalMs: 400 },
  error: null,
});

const receipt = (text: string): Event => ({
  type: "tool.result",
  result: { callId: "c1", content: [], outcome: "done", undo: null, receipt: text },
  durationMs: 1,
});

function showModalOpens(): void {
  vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
    this.setAttribute("open", "");
  });
}

afterEach(() => {
  vi.restoreAllMocks();
  window.getSelection()?.removeAllRanges();
});

describe("the answer opened large", () => {
  it("opens nothing before the answer has text or a receipt", async () => {
    const { turn, clock } = await turnAt("answer_stream", 1_200);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    const answer = root.querySelector<HTMLElement>(".answer");
    expect(answer?.classList.contains("openable") ?? false).toBe(false);
    answer?.click();
    answer?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
  });

  it("lights up under the pointer once it has text, and says how it opens", async () => {
    const { turn, clock } = await turnAt("answer_stream", 10_000);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    const answer = find(root, ".answer");
    expect(answer.classList.contains("openable")).toBe(true);
    const hint = answer.getAttribute("aria-describedby");
    expect(hint).not.toBeNull();
    expect(document.getElementById(hint ?? "")?.textContent).toBe(texts.answer.open);
    expect(answer.tabIndex).toBe(0);
    // happy-dom applies no component style: read the hover rule.
    expect(answerSource).toMatch(/\.answer\.openable\s*\{[^}]*cursor:\s*pointer;/);
    expect(answerSource).toMatch(/\.answer\.openable:hover\s*\{[^}]*background-color:\s*var\(--color-accent-fill\);/);
  });

  it("opens the whole answer under the request on a click, and closes on Escape", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("answer_stream", 10_000);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    find(root, ".answer").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(document.body, "dialog");
    expect(HTMLDialogElement.prototype.showModal).toHaveBeenCalled();
    expect(find(dialog, "h2").textContent).toBe("Cherche les derniers résultats du build et résume-moi les erreurs.");
    expect(find(dialog, ".whole").textContent).toBe(turn.text);

    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
  });

  it("says a long answer opens whole, by a link that gets the focus back", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("long_answer", 20_000);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    expect(root.querySelector(".see-sources")).toBeNull();
    const link = find<HTMLButtonElement>(root, ".read-all");
    link.click();
    flushSync();
    const dialog = find<HTMLDialogElement>(document.body, "dialog");
    expect(dialog.classList.contains("split")).toBe(false);
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
    expect(document.activeElement).toBe(link);
  });

  it("opens the pages read beside the answer, a number of the text leading to its page", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("activity_turn", 20_000);
    turn.text = "Le délai est en cause [2].";
    const root = render(Answer, { turn, clock, reducedMotion: true });
    find(root, ".see-sources").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(document.body, "dialog");
    const pages = [...dialog.querySelectorAll<HTMLAnchorElement>(".sources a")];
    expect(pages.map((a) => a.getAttribute("href"))).toEqual([
      "https://github.com/jarvis/ci",
      "https://jestjs.io/docs/troubleshooting",
      "https://www.postgresql.org/docs/current/runtime-config-connection.html",
    ]);
    expect(find(dialog, ".aside").textContent).toContain(texts.answer.webNote);
    find(dialog, ".whole button").click();
    expect(document.activeElement).toBe(pages[1]);
  });

  it("says nothing of the web for pages of this computer only", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("activity_turn", 20_000);
    for (const step of turn.steps) {
      for (const part of step.result?.content ?? []) if (part.type === "resource_link") part.uri = "http://127.0.0.1/page";
    }
    const root = render(Answer, { turn, clock, reducedMotion: true });
    find(root, ".see-sources").click();
    flushSync();
    const aside = find(document.body, "dialog .aside");
    expect(aside.querySelector(".sources li")).not.toBeNull();
    expect(aside.textContent).not.toContain(texts.answer.webNote);
  });

  it("opens on Enter while the answer has the focus", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("answer_stream", 10_000);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    const answer = find(root, ".answer");
    answer.focus();
    const enter = new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true });
    answer.dispatchEvent(enter);
    flushSync();
    expect(enter.defaultPrevented).toBe(true);
    expect(find(document.body, "dialog .whole").textContent).toBe(turn.text);
  });

  it("leaves a selection of words selected instead of opening", async () => {
    showModalOpens();
    const { turn, clock } = await turnAt("answer_stream", 10_000);
    const root = render(Answer, { turn, clock, reducedMotion: true });
    const answer = find(root, ".answer");
    window.getSelection()?.selectAllChildren(find(answer, ".text-answer"));
    answer.click();
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
  });

  it("keeps each piece of text written after an action on its own line", async () => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(() => undefined);
    const { turn, clock } = await turnAt("answer_stream", 10_000);
    turn.text = "Je cherche.\nTrouvé : **x.docx**.";
    const root = render(Answer, { turn, clock, reducedMotion: true });
    find(root, ".answer").click();
    flushSync();
    expect(find(document.body, ".whole").textContent).toBe("Je cherche.\nTrouvé : x.docx.");
    // happy-dom applies no component style: read the rule that keeps the breaks.
    expect(panel).toMatch(/\.whole\s*\{[^}]*white-space:\s*pre-line;/);
  });

  it("is reached by the keyboard as soon as it has text, before the voice says a word", () => {
    showModalOpens();
    const { turn, send } = voicedTurn();
    const root = render(Answer, { turn, clock: { now: () => 10 }, reducedMotion: true });
    const answer = find(root, ".answer");
    expect(answer.tabIndex).toBe(-1);

    send({ type: "turn.delta", text: "Bonjour. Il fait beau." });
    expect(root.querySelectorAll(".word")).toHaveLength(0);
    expect(answer.tabIndex).toBe(0);
    answer.focus();
    answer.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    flushSync();
    expect(find(document.body, "dialog .whole").textContent).toBe("Bonjour. Il fait beau.");
  });

  it("keeps the focus and the caret from the turn's end to the voice's first word", () => {
    const { turn, send } = voicedTurn();
    const root = render(Answer, { turn, clock: { now: () => 10 }, reducedMotion: true });
    send({ type: "turn.delta", text: "Bonjour." });
    const answer = find(root, ".answer");
    answer.focus();

    send(ended("done"));
    expect(root.querySelector(".answer")).toBe(answer);
    expect(document.activeElement).toBe(answer);
    expect(answer.tabIndex).toBe(0);
    expect(answer.querySelector(".caret")).not.toBeNull();

    send({ type: "speech.sentence", end: 8 });
    expect(root.querySelectorAll(".word")).toHaveLength(1);
    expect(answer.querySelector(".caret")).toBeNull();
    expect(document.activeElement).toBe(answer);
  });

  it("opens on a receipt alone, with no caret once the turn is done", () => {
    showModalOpens();
    const { turn, send } = voicedTurn();
    const root = render(Answer, { turn, clock: { now: () => 10 }, reducedMotion: true });
    send(receipt("Rappel créé : « garage »"));
    send(ended("done"));
    const answer = find(root, ".answer");
    expect(answer.querySelector(".caret")).toBeNull();
    answer.click();
    flushSync();
    expect(find(document.body, "dialog .receipts li").textContent).toContain("Rappel créé : « garage »");
  });

  it("stays closed on the next turn, once open on the one before", () => {
    showModalOpens();
    const state = liveState();
    let seq = 0;
    const send = (turnId: string, event: Event): void => {
      seq += 1;
      apply(state, { seq, tsMs: seq, turnId, event });
      flushSync();
    };
    const start: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } };
    send("turn-1", start);
    const root = render(Answer, {
      get turn() {
        return state.turn;
      },
      clock: { now: () => 10 },
      reducedMotion: true,
    });
    send("turn-1", { type: "turn.delta", text: "Bonjour." });
    find(root, ".answer").click();
    flushSync();
    expect(document.body.querySelector("dialog")).not.toBeNull();
    // The same turn read again after a gap in the events: still open.
    if (state.turn !== null) state.turn = { ...state.turn };
    flushSync();
    expect(document.body.querySelector("dialog")).not.toBeNull();
    send("turn-1", ended("done"));
    send("turn-2", start);
    send("turn-2", receipt("Rappel créé"));
    expect(find(root, ".receipts li").textContent).toContain("Rappel créé");
    expect(document.body.querySelector("dialog")).toBeNull();
  });

  it("is passed over by the keyboard when a turn fails with no text", () => {
    const { turn, send } = voicedTurn();
    const root = render(Answer, { turn, clock: { now: () => 10 }, reducedMotion: true });
    send(ended("failed"));
    const answer = find(root, ".answer");
    expect(answer.tabIndex).toBe(-1);
    expect(answer.querySelector(".caret")).toBeNull();
  });

  it("draws no caret beside a failure said before the first word shows", () => {
    const { turn, send } = voicedTurn();
    // A clock behind the events: no word is due yet.
    const root = render(Answer, { turn, clock: { now: () => 0 } });
    send({ type: "turn.delta", text: "Bonjour." });
    send(ended("failed"));
    const answer = find(root, ".answer");
    expect(answer.querySelectorAll(".word")).toHaveLength(0);
    expect(find(answer, "[role=status]").textContent).toBe(texts.answer.failed);
    expect(answer.querySelector(".caret")).toBeNull();
  });
});

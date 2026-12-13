// @vitest-environment happy-dom
// The answer opened large: under the pointer it lights up, and a click or
// Enter opens it whole in a modal panel under the request, its lines kept,
// closed by Escape.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadFixture } from "../../demo/fixtures";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { texts } from "../../texts";
import { find, render } from "../../ui/test/mount";
import answerSource from "./Answer.svelte?raw";
import panel from "./AnswerPanel.svelte?raw";
import Answer from "./Answer.svelte";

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
  it("opens nothing before the answer has text", async () => {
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
    expect(find(dialog, ".subtitle").textContent).toBe("« Cherche les derniers résultats du build et résume-moi les erreurs. »");
    expect(find(dialog, ".whole").textContent).toBe(turn.text);

    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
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
});

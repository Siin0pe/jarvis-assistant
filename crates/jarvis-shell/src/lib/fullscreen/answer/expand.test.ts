// @vitest-environment happy-dom
// « Agrandir » in the full screen's footer: the whole answer in a large
// panel, its lines kept, closed by Escape.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import { loadFixture } from "../../demo/fixtures";
import { apply, initialState, type TurnView } from "../../stores/hud";
import { find, render } from "../../ui/test/mount";
import panel from "./AnswerPanel.svelte?raw";
import ExpandAnswer from "./ExpandAnswer.svelte";

/** The turn at `atMs` after the fixture's first event. */
async function turnAt(name: string, atMs: number): Promise<TurnView> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  for (const e of events) if (e.tsMs <= events[0].tsMs + atMs) apply(state, e);
  if (state.turn === null) throw new Error("no turn");
  return state.turn;
}

describe("the answer opened large", () => {
  it("offers nothing before the answer has text", async () => {
    const root = render(ExpandAnswer, { turn: await turnAt("answer_stream", 1_200) });
    expect(root.querySelector("button")).toBeNull();
  });

  it("opens the whole answer in a modal panel under the request, and closes on Escape", async () => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(function (this: HTMLDialogElement) {
      this.setAttribute("open", "");
    });
    const turn = await turnAt("answer_stream", 10_000);
    const root = render(ExpandAnswer, { turn });
    find(root, "button.expand").click();
    flushSync();
    const dialog = find<HTMLDialogElement>(document.body, "dialog");
    expect(HTMLDialogElement.prototype.showModal).toHaveBeenCalled();
    expect(find(dialog, ".subtitle").textContent).toBe("« Cherche les derniers résultats du build et résume-moi les erreurs. »");
    expect(find(dialog, ".whole").textContent).toBe(turn.text);

    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    flushSync();
    expect(document.body.querySelector("dialog")).toBeNull();
  });

  it("keeps each piece of text written after an action on its own line", async () => {
    vi.spyOn(HTMLDialogElement.prototype, "showModal").mockImplementation(() => undefined);
    const turn = await turnAt("answer_stream", 10_000);
    turn.text = "Je cherche.\nTrouvé : **x.docx**.";
    const root = render(ExpandAnswer, { turn });
    find(root, "button.expand").click();
    flushSync();
    const whole = find(document.body, ".whole");
    expect(whole.textContent).toBe("Je cherche.\nTrouvé : x.docx.");
    // happy-dom applies no component style: read the rule that keeps the breaks.
    expect(panel).toMatch(/\.whole\s*\{[^}]*white-space:\s*pre-line;/);
  });
});

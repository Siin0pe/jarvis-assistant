// @vitest-environment happy-dom
// What the page's script tells the HUD by itself: its content's height, and
// the Escape it leaves alone.
import { afterEach, describe, expect, it, vi } from "vitest";
import { connect } from "./jarvis-window.js";

/** A document of its own, with the HUD's side of the port. */
function page() {
  const doc = document.implementation.createHTMLDocument();
  let observed: () => void = () => {};
  const made = vi.fn();
  class Observer {
    constructor(callback: () => void) {
      made();
      observed = callback;
    }
    observe(): void {}
  }
  Object.defineProperty(doc, "defaultView", { value: { ResizeObserver: Observer } });
  let hud: (data: unknown) => void = () => {};
  const post = vi.fn();
  connect({ post, listen: (onmessage) => (hud = onmessage) }, doc, { onhello: () => {}, onchanged: () => {} });
  return { doc, post, made, hud: (data: unknown) => hud(data), resize: () => observed() };
}

const HELLO = { type: "hello", api: 1, lang: "fr", theme: {} };

afterEach(() => vi.restoreAllMocks());

describe("connect", () => {
  it("tells the HUD the content's height once it took its look, and at each change", () => {
    const { doc, post, made, hud, resize } = page();
    expect(made).not.toHaveBeenCalled();
    hud(HELLO);
    hud(HELLO);
    expect(made).toHaveBeenCalledTimes(1);
    vi.spyOn(doc.documentElement, "getBoundingClientRect").mockReturnValue({ height: 209.4 } as DOMRect);
    resize();
    expect(post).toHaveBeenLastCalledWith({ type: "height", height: 210 });
  });

  it("asks to close on an Escape the page left alone", () => {
    const { doc, post } = page();
    const escape = () => new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    const taken = escape();
    taken.preventDefault();
    doc.body.dispatchEvent(taken);
    expect(post).not.toHaveBeenCalled();
    doc.body.dispatchEvent(escape());
    expect(post).toHaveBeenCalledWith({ type: "close" });
  });

  it("only leaves a filled field on the first Escape", () => {
    const { doc, post } = page();
    const field = doc.body.appendChild(doc.createElement("textarea"));
    field.value = "brouillon";
    const blur = vi.spyOn(field, "blur");
    const escape = () => new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    field.dispatchEvent(escape());
    expect(blur).toHaveBeenCalled();
    expect(post).not.toHaveBeenCalled();
    field.value = "";
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, repeat: true }));
    expect(post).not.toHaveBeenCalled();
    field.dispatchEvent(escape());
    expect(post).toHaveBeenCalledWith({ type: "close" });
  });
});

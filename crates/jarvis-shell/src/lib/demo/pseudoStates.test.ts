// @vitest-environment happy-dom
// The demo's forced hover and focus (`?demo=components`).
import { afterEach, describe, expect, it } from "vitest";
import { forcePseudoStates } from "./pseudoStates";

afterEach(() => {
  document.head.innerHTML = "";
  document.body.innerHTML = "";
});

function page(css: string, body: string): HTMLElement {
  const style = document.createElement("style");
  style.textContent = css;
  document.head.append(style);
  document.body.innerHTML = body;
  return document.body;
}

/** The text of the style element the demo adds. */
function copies(): string {
  return document.head.querySelector('style[data-demo="pseudo-states"]')?.textContent ?? "";
}

describe("forcePseudoStates", () => {
  it("copies hover and focus rules as classes, and only those", () => {
    forcePseudoStates(page(".b:hover::before { color: red; } .c:focus-visible { outline: 1px solid; } .d { color: blue; }", ""));
    expect(copies()).toContain(".b.pseudo-hover::before");
    expect(copies()).toContain(".c.pseudo-focus-visible");
    expect(copies()).not.toContain(".d");
  });

  it("keeps a rule's media condition", () => {
    forcePseudoStates(page("@media (min-width: 1px) { .b:hover { color: red; } }", ""));
    expect(copies()).toMatch(/@media \(min-width: 1px\) \{ \.b\.pseudo-hover/);
  });

  it("marks every element of a hover cell, and only the focusable ones of a focus cell", () => {
    const root = page(
      "",
      `<div data-pseudo="hover"><label><span>a</span><input></label></div>
       <div data-pseudo="focus"><label><span>b</span><input id="f"></label></div>
       <div><button id="plain"></button></div>`,
    );
    forcePseudoStates(root);
    expect(root.querySelectorAll(".pseudo-hover")).toHaveLength(3);
    expect([...root.querySelectorAll(".pseudo-focus-visible")].map((e) => e.id)).toEqual(["f"]);
    expect(root.querySelector("#plain")?.className).toBe("");
  });
});

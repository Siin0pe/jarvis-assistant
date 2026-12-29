// The dashes move on their own layer: on the element that dims the screen,
// each step repaints all of it. Read from the component's style, since
// happy-dom draws nothing.
import { describe, expect, it } from "vitest";
import source from "./Selection.svelte?raw";

const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");

/** The body of the block whose selector is exactly `selector`. */
function block(selector: string): string {
  const found = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find(([, head]) => head?.trim() === selector);
  if (found?.[2] === undefined) throw new Error(`no block for ${selector}`);
  return found[2];
}

describe("the selection's style", () => {
  it("leaves no background on the element that dims the screen", () => {
    expect(block(".selection")).not.toContain("background");
  });

  it("moves each of the four edges of its own layer", () => {
    const edges = block(".selection::after");
    expect(edges).toContain("will-change: transform");
    expect(edges.match(/var\(--ants\)/g)).toHaveLength(4);
  });
});

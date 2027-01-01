// The journey's frame and the model step, read from their style, since
// happy-dom lays out nothing: the step scrolls alone in one area, the buttons
// stay at the foot of the panel, and every model of the list
// writes its lines in one colour, a model the card cannot hold adding its reason.
import { describe, expect, it } from "vitest";
import radioCard from "../ui/RadioCard.svelte?raw";
import mainWindow from "../windows/MainWindow.svelte?raw";
import journey from "./Journey.svelte?raw";
import modelStep from "./steps/ModelStep.svelte?raw";

/** The declarations of the block whose selector is exactly `selector`. */
function declarations(source: string, selector: string): Record<string, string> {
  const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
  const block = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find(
    ([, head]) => head.replace(/\s+/g, " ").trim() === selector,
  );
  if (block === undefined) throw new Error(`no block for ${selector}`);
  return Object.fromEntries(
    block[2]
      .split(";")
      .map((line) => line.split(":").map((part) => part.trim()))
      .filter(([name]) => name),
  );
}

/** Every selector of `source`'s style. */
function selectors(source: string): string[] {
  const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");
  return [...css.matchAll(/([^{}]+)\{[^{}]*\}/g)].map(([, head]) => head.replace(/\s+/g, " ").trim());
}

describe("the journey's frame", () => {
  it("scrolls the step alone, across the whole column right of the rail, vertically only", () => {
    const scroll = declarations(journey, ".scroll");
    expect(scroll.overflow).toBe("hidden auto");
    expect(scroll["min-height"]).toBe("0");
    expect(scroll["max-width"]).toBeUndefined();
    expect(declarations(journey, ".content")["flex-direction"]).toBe("column");
  });

  it("keeps the buttons out of the scrolled area, at the foot of the column", () => {
    const foot = declarations(journey, ".foot");
    expect(foot.flex).toBe("none");
    expect(foot["margin-top"]).toBe("auto");
    expect(journey.indexOf('<footer class="foot">')).toBeGreaterThan(journey.indexOf('<div class="scroll">'));
    expect(journey.slice(journey.indexOf('<div class="scroll">'), journey.indexOf('<footer class="foot">'))).not.toContain("<Button");
  });
});

describe("the journey's notices", () => {
  it("take their own band, so they cover none of the step's buttons", () => {
    expect(declarations(mainWindow, ".journey-window")["flex-direction"]).toBe("column");
    expect(declarations(mainWindow, ".journey-notices").position).toBeUndefined();
    expect(declarations(mainWindow, ".journey-frame")["min-height"]).toBe("0");
  });
});

describe("the model step's rows", () => {
  it("adds no colour of its own to a model the card cannot hold: the card draws it disabled", () => {
    expect(selectors(modelStep).filter((selector) => selector.includes(".disabled ."))).toEqual([]);
  });

  it("writes what a model brings and its download in one colour, and its reason in the warning colour", () => {
    // What a model brings is the card's help line; its download takes its colour.
    expect(declarations(modelStep, ".facts, .reason").color).toBe(declarations(radioCard, ".description").color);
    expect(declarations(modelStep, ".reason").color).toBe("var(--color-warning)");
  });
});

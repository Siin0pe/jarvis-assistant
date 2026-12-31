// The journey's frame and the model step, read from their style, since
// happy-dom lays out nothing: the step scrolls in one area whose bar runs
// along the window's edge, its last line stays above the footer, every
// button of the frame takes the text's face, and every model of the list
// writes its lines in one colour, a model the card cannot hold adding its reason.
import { describe, expect, it } from "vitest";
import button from "../ui/Button.svelte?raw";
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
  it("scrolls the step in one area as wide as the column right of the rail, vertically only", () => {
    const content = declarations(journey, ".content");
    expect(content.overflow).toBe("hidden auto");
    expect(content["max-width"]).toBeUndefined();
    expect(content.padding).toBeUndefined();
  });

  it("centres the step's column inside the area and pads it, so the last line clears the footer", () => {
    const column = declarations(journey, ".column");
    expect(column["max-width"]).toBe("calc(var(--width-prose) + 2 * var(--space-48))");
    expect(column["min-height"]).toBe("100%");
    expect(column.margin).toBe("0 auto");
    expect(column.padding).toBe("var(--space-48)");
    expect(column.overflow).toBeUndefined();
  });

  it("gives every button of the journey the text's face", () => {
    const frame = declarations(journey, ".journey");
    expect(frame["--button-font"]).toBe("var(--font-sans)");
    expect(frame["--button-tracking"]).toBe("normal");
    const face = declarations(button, ".button");
    expect(face["font-family"]).toBe("var(--button-font, var(--font-condensed))");
    expect(face["letter-spacing"]).toBe("var(--button-tracking, var(--tracking-button))");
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

describe("the rail of a narrow window", () => {
  // In a 200 px column, a wide padding pushes « téléchargement » out of its
  // step, and the download under the steps out of sight.
  it("narrows its padding so the steps' words hold", () => {
    const narrow = /@media \(max-width: 1199px\)\s*\{\s*\.rail\s*\{([^}]*)\}/.exec(journey)?.[1];
    expect(narrow).toContain("padding: var(--space-24) var(--space-12);");
  });
});

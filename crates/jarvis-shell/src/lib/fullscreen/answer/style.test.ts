// The request's box and the answer's scroll only past their lines: a box
// whose text overflows by the height of its glyph boxes scrolls with every
// line in view, takes the fade of a hidden line (`.scrolled`) and draws its
// first line faded. Read from the component's style, since happy-dom lays
// out no text.
import { describe, expect, it } from "vitest";
import screen from "../../screens/Fullscreen.svelte?raw";
import { places } from "../geometry";
import source from "./Answer.svelte?raw";

/** A screen with nothing open beside the core. */
const REST = {
  minimal: false,
  bar: "left",
  card: false,
  notices: false,
  window: "none",
  activity: false,
  startHeight: 0,
  cornerHeight: 0,
  noticesHeight: 0,
  cardHeight: 0,
  raised: 0,
} as const;

const css = (source.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "");

const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)];

/** The declarations of the block whose selector is exactly `selector`. */
function declarations(selector: string): Record<string, string> {
  const block = blocks.find(([, head]) => head.replace(/\s+/g, " ").trim() === selector);
  if (block === undefined) throw new Error(`no block for ${selector}`);
  return Object.fromEntries(
    block[2]
      .split(";")
      .map((line) => line.split(":").map((part) => part.trim()))
      .filter(([name]) => name),
  );
}

describe("the answer's style", () => {
  it("keeps the text of each box as tall as its lines, so a text that fits never scrolls", () => {
    expect(declarations(".scroll > p").overflow).toBe("clip");
  });

  // `lineChars` counts the lines on the box's width: a box narrower than the
  // reading width, beside a card, holds shorter lines.
  it("counts the answer's lines on the width it is given, the reading width at rest", () => {
    expect(declarations(".answer-frame.compact")["max-width"]).toBe("var(--width-prose)");
    expect(screen).toContain("perLine={lineChars(at.unit, at.talk.width)}");
    for (const [width, height] of [[1440, 900], [1920, 1080], [1280, 800], [960, 600]]) {
      const at = places({ ...REST, width, height });
      expect(at.talk.width).toBeGreaterThanOrEqual(640 * at.unit);
    }
  });

  it("fades the top line only once the box scrolled", () => {
    expect(declarations(".scroll")["--top"]).toBe("var(--color-mask)");
    expect(declarations(".scroll.scrolled")["--top"]).toBe("transparent");
  });

  it("draws a box's keyboard focus on its frame, out of reach of the fade", () => {
    const ring = declarations(".frame:has(> .scroll:focus-visible)");
    expect(ring.outline).toBe("var(--focus-ring)");
    expect(ring["outline-offset"]).toBe("var(--space-4)");
    expect(declarations(".scroll:focus-visible").outline).toBe("none");
    const frames = blocks.filter(([, head]) => head.includes("frame"));
    for (const [, , body] of frames) expect(body).not.toMatch(/mask|overflow|clip-path/);
  });

  it("writes the answer in the text's colour and the request muted", () => {
    expect(declarations(".answer").color).toBeUndefined();
    expect(declarations(".text-answer").color).toBeUndefined();
    expect(declarations(".request").color).toBe("var(--color-text-muted)");
    expect(declarations(".request.live").color).toBe("var(--color-text-soft)");
  });

  it("writes how a turn ended on a line of its own", () => {
    expect(declarations(".text-answer > :global(.ending:not(:empty))").display).toBe("block");
  });

  it("hides the suggestions under a long answer, which takes their room", () => {
    expect(screen).toContain(".bottom:has(:global(.answer.compact)) > :global(.suggestions),");
  });

  it("bounds a long answer to the whole lines left under the core", () => {
    expect(declarations(".answer.compact.bounded")["max-height"]).toBe("calc(var(--long-lines) * var(--line))");
    expect(screen).toContain("under={height - at.talk.top - at.talk.bottom - (chooseModel ?");
  });
});

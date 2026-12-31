// The request's box and the answer's scroll only past their lines: a box
// whose text overflows by the height of its glyph boxes scrolls with every
// line in view, takes the fade of a hidden line (`.scrolled`) and draws its
// first line faded. Read from the component's style, since happy-dom lays
// out no text.
import { describe, expect, it } from "vitest";
import screen from "../../screens/Fullscreen.svelte?raw";
import source from "./Answer.svelte?raw";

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

  // `lineChars` counts on that width: a narrower bottom would wrap an answer
  // kept at its full size past its box, on a large window.
  it("leaves the answer its reading width on any window", () => {
    expect(declarations(".answer-frame")["max-width"]).toBe("var(--width-prose)");
    const inset = "max(var(--edge-x), calc(50% - max(var(--size-answer-half), var(--width-prose) / 2)))";
    expect(screen).toContain(`left: ${inset};`);
    expect(screen).toContain(`right: ${inset};`);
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
    expect(declarations(".partial")["font-style"]).toBe("italic");
  });
});

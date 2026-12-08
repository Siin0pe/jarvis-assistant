// Checks base.css's rules that keep a window of Jarvis from scrolling as a
// document (JAR-221): a hidden status line after the full screen made the
// page 16 px higher than the window and put a scroll bar on the right; and
// the scroll bars drawn in the theme (JAR-227).
// Run: node --test crates/jarvis-shell/src/lib/design/base.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("./base.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of the block whose selector list is exactly `selector`. */
function declarations(selector) {
  // A block nested in an at-rule is found by itself: no body holds a brace.
  const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)];
  const block = blocks.find(([, head]) => head.replace(/\s+/g, " ").trim() === selector);
  assert.ok(block, `no block for ${selector}`);
  return Object.fromEntries(
    block[2]
      .split(";")
      .map((line) => line.split(":").map((part) => part.trim()))
      .filter(([name]) => name),
  );
}

test("the document never scrolls: each screen scrolls in its own frame", () => {
  assert.equal(declarations("html, body").overflow, "hidden");
});

test("a visually hidden line is pinned to the top left, out of the flow's end", () => {
  const rules = declarations(".visually-hidden");
  assert.equal(rules.position, "absolute");
  assert.equal(rules.top, "0");
  assert.equal(rules.left, "0");
});

// JAR-227: the system's scroll bars looked out of place; every scrolling area
// gets a thin thumb in the theme's dimmed accent on a transparent track.

test("a WebKit or Chromium scroll bar is thin, on a transparent track", () => {
  const bar = declarations("::-webkit-scrollbar");
  assert.equal(bar.width, "var(--space-6)");
  assert.equal(bar.height, "var(--space-6)");
  assert.equal(declarations("::-webkit-scrollbar-track, ::-webkit-scrollbar-corner").background, "transparent");
});

test("the thumb is the dimmed accent at rest, the accent while hovered or dragged", () => {
  assert.equal(declarations("::-webkit-scrollbar-thumb").background, "var(--color-line-strong)");
  assert.equal(
    declarations("::-webkit-scrollbar-thumb:hover, ::-webkit-scrollbar-thumb:active").background,
    "var(--color-accent)",
  );
});

test("an engine without the prefixed rules gets the standard thin bar in the theme", () => {
  // Chromium 121 and later drop the prefixed rules once a standard one
  // applies, so the standard ones must stay behind this condition.
  assert.match(css, /@supports not selector\(::-webkit-scrollbar\)\s*\{\s*\*\s*\{/);
  const rules = declarations("*");
  assert.equal(rules["scrollbar-width"], "thin");
  assert.equal(rules["scrollbar-color"], "var(--color-line-strong) transparent");
  assert.equal(declarations("*:hover")["scrollbar-color"], "var(--color-accent) transparent");
});

test("no scroll bar rule names a colour of its own: both themes come from the tokens", () => {
  const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(
    ([, head, body]) => head.includes("scrollbar") || body.includes("scrollbar"),
  );
  assert.equal(blocks.length, 6);
  for (const [, , body] of blocks) {
    assert.doesNotMatch(body, /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
  }
});

// Checks base.css's rules that keep a window of Jarvis from scrolling as a
// document, and the scroll bars drawn in the theme.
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

test("a page draws no background before its root is mounted", () => {
  // The orb's window is shown as it is created, when the computer starts Jarvis.
  assert.equal(declarations("body:has(> #app:empty)").background, "transparent");
  const html = readFileSync(new URL("../../../index.html", import.meta.url), "utf8");
  assert.match(html, /<body>\s*<div id="app"><\/div>\s*<\/body>/);
});

test("a visually hidden line is pinned to the top left, out of the flow's end", () => {
  const rules = declarations(".visually-hidden");
  assert.equal(rules.position, "absolute");
  assert.equal(rules.top, "0");
  assert.equal(rules.left, "0");
});

test("the standard scroll bar rules apply only to an engine without the prefixed ones", () => {
  // Chromium 121 and later drop the prefixed rules once a standard one
  // applies, so the standard ones stay behind this condition.
  assert.match(css, /@supports not selector\(::-webkit-scrollbar\)\s*\{\s*\*\s*\{/);
});

test("no scroll bar rule names a colour of its own: both themes come from the tokens", () => {
  const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(
    ([, head, body]) => head.includes("scrollbar") || body.includes("scrollbar"),
  );
  assert.ok(blocks.length > 0);
  for (const [, , body] of blocks) {
    assert.doesNotMatch(body, /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
  }
});

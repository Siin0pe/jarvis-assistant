// Checks base.css's rules that keep a window of Jarvis from scrolling as a
// document (JAR-221): a hidden status line after the full screen made the
// page 16 px higher than the window and put a scroll bar on the right.
// Run: node --test crates/jarvis-shell/src/lib/design/base.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("./base.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of the block whose selector list is exactly `selector`. */
function declarations(selector) {
  const blocks = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)];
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

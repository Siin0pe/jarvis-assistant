import assert from "node:assert/strict";
import test from "node:test";

import { EDITS, label, locate, lost, plain, units } from "./compare-rules.mjs";

test("a link is reduced to its label, so a moved target does not count as a change", () => {
  assert.equal(plain("see [the table](docs/a.md#x) and [b](../b.md)  "), "see the table and b");
});

test("units are the lines that carry content, not blanks, headings or code", () => {
  const old = "# Title\n\n- **Rule**: a\n```sh\ncmd\n```\ntext\n";
  assert.deepEqual(units(old), [
    { line: 3, text: "- **Rule**: a" },
    { line: 7, text: "text" },
  ]);
});

test("a line found in the new files has its place, whatever its link targets", () => {
  const old = "- **Rule**: see [x](a.md)\n- **Other**: b\n";
  const now = new Map([
    ["docs/rules/tests.md", "intro\n- **Rule**: see [x](../a.md)\n"],
    ["crates/a/AGENTS.md", "- **Other**: b\n"],
  ]);
  const located = locate(old, now);
  assert.deepEqual(located.map((entry) => entry.places), [["docs/rules/tests.md:2"], ["crates/a/AGENTS.md:1"]]);
  assert.deepEqual(lost(located), []);
});

test("a rule whose words changed, or that is gone, is lost", () => {
  const old = "- **Rule**: first\n- **Gone**: second\n";
  const now = new Map([["AGENTS.md", "- **Rule**: first, reworded\n"]]);
  const missing = lost(locate(old, now));
  assert.deepEqual(missing.map((entry) => label(entry.unit.text)), ["Rule", "Gone"]);
});

test("a line written twice in the old file needs two places", () => {
  const old = "- same\n- same\n";
  assert.equal(lost(locate(old, new Map([["AGENTS.md", "- same\n"]]))).length, 1);
  assert.equal(lost(locate(old, new Map([["AGENTS.md", "- same\n- same\n"]]))).length, 0);
});

test("a line edited on purpose is found in its edited form and marked", () => {
  const [from, to, why] = EDITS[0];
  const old = `- ${from}\n`;
  const located = locate(old, new Map([["AGENTS.md", `- ${to}\n`]]));
  assert.deepEqual(lost(located), []);
  assert.equal(located[0].edited, why);
  assert.equal(lost(locate(old, new Map([["AGENTS.md", `- ${from}\n`]]))).length, 1, "the old form is no longer expected");
});

test("every edit names a reason", () => {
  for (const [from, to, why] of EDITS) {
    assert.notEqual(from, to);
    assert.ok(why.length > 10, from);
  }
});

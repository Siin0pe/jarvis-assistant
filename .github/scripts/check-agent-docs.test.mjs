import assert from "node:assert/strict";
import test from "node:test";

import {
  ROOT_MAX_LINES,
  brokenLinks,
  brokenReferences,
  duplicateProblems,
  isRuleFile,
  knownTitles,
  lineCount,
  pairingProblems,
  rootProblems,
  ruleTitle,
} from "./check-agent-docs.mjs";

const lines = (count) => `${"line\n".repeat(count)}`;

test("the root passes under the limit and fails at it", () => {
  assert.deepEqual(rootProblems(lines(ROOT_MAX_LINES - 1)), []);
  assert.equal(rootProblems(lines(ROOT_MAX_LINES)).length, 1);
  assert.equal(rootProblems(lines(450)).length, 1);
  assert.deepEqual(rootProblems("a\nb\nc", 4), []);
  assert.equal(rootProblems("a\nb\nc", 3).length, 1);
});

test("counts lines as wc -l does, a last line without a newline included", () => {
  assert.equal(lineCount(""), 0);
  assert.equal(lineCount("a\nb"), 2);
  assert.equal(lineCount("a\nb\n"), 2);
});

test("a rule is a bullet or a numbered item that opens with a bold title", () => {
  assert.equal(ruleTitle("- **Never skip a check**: why"), "Never skip a check");
  assert.equal(ruleTitle("  1. **Leaves first**: the types"), "Leaves first");
  assert.equal(ruleTitle("- a bullet without a title"), null);
  assert.equal(ruleTitle("text **bold** in a sentence"), null);
  assert.equal(ruleTitle("| **a** | table |"), null);
});

test("the rule files are the root, the folders' AGENTS.md and the theme files", () => {
  for (const path of ["AGENTS.md", "crates/jarvis-voice/AGENTS.md", "plugins/AGENTS.md", "docs/rules/tests.md"]) {
    assert.equal(isRuleFile(path), true, path);
  }
  for (const path of ["CLAUDE.md", "README.md", "docs/architecture.md", "docs/rules/sub/x.md", "docs/refactor-grid.md"]) {
    assert.equal(isRuleFile(path), false, path);
  }
});

test("an AGENTS.md below the root needs a CLAUDE.md of one line beside it", () => {
  const ok = new Map([
    ["AGENTS.md", "root"],
    ["CLAUDE.md", "@AGENTS.md\n"],
    ["crates/a/AGENTS.md", "rules"],
    ["crates/a/CLAUDE.md", "@AGENTS.md\n"],
  ]);
  assert.deepEqual(pairingProblems(ok), []);

  const missing = new Map([["crates/a/AGENTS.md", "rules"]]);
  assert.match(pairingProblems(missing)[0], /crates\/a\/AGENTS\.md: no crates\/a\/CLAUDE\.md/);

  const other = new Map([["crates/a/AGENTS.md", "rules"], ["crates/a/CLAUDE.md", "# rules\n@AGENTS.md\n"]]);
  assert.match(pairingProblems(other)[0], /must hold `@AGENTS\.md` and nothing else/);

  const orphan = new Map([["crates/b/CLAUDE.md", "@AGENTS.md\n"]]);
  assert.match(pairingProblems(orphan)[0], /no crates\/b\/AGENTS\.md beside it/);
});

test("a rule title found twice is reported with both places, in one file or two", () => {
  const files = new Map([
    ["AGENTS.md", "- **Same rule**: a\n- **Other**: b\n"],
    ["docs/rules/tests.md", "intro\n- **same rule**: c\n"],
    ["crates/a/AGENTS.md", "- **Same rule**: d\n"],
  ]);
  const found = duplicateProblems(files);
  assert.equal(found.length, 1);
  assert.match(found[0], /same rule/);
  assert.match(found[0], /AGENTS\.md:1/);
  assert.match(found[0], /docs\/rules\/tests\.md:2/);
  assert.match(found[0], /crates\/a\/AGENTS\.md:1/);
});

test("a bullet without a bold title is a duplicate when copied whole", () => {
  const bullet = "- A rule written as a plain bullet, long enough to be a rule and not a label.";
  const files = new Map([["docs/rules/code.md", `${bullet}\n- short\n`], ["crates/a/AGENTS.md", `${bullet}\n- short\n`]]);
  const found = duplicateProblems(files);
  assert.equal(found.length, 1);
  assert.match(found[0], /docs\/rules\/code\.md:1, crates\/a\/AGENTS\.md:1/);
});

test("a rule title in a code block or in another file is not a rule", () => {
  const files = new Map([
    ["AGENTS.md", "```\n- **Same**: shown\n```\n- **Same**: real\n"],
    ["docs/architecture.md", "- **Same**: elsewhere\n"],
  ]);
  assert.deepEqual(duplicateProblems(files), []);
});

test("a relative link must point at a file that exists", () => {
  const exists = (file) => ["docs/rules/tests.md", "docs/decisions/ADR-0001.md"].includes(file);
  assert.deepEqual(brokenLinks("AGENTS.md", "[a](docs/rules/tests.md#x) [b](https://x.y/z) [c](#top) [d](jarvis_protocol::Turn)", exists), []);
  assert.deepEqual(brokenLinks("crates/a/AGENTS.md", "[a](../../docs/decisions/ADR-0001.md)", exists), []);
  const found = brokenLinks("crates/a/AGENTS.md", "ok\n[a](docs/rules/tests.md)", exists);
  assert.equal(found.length, 1);
  assert.match(found[0], /crates\/a\/AGENTS\.md:2: link to docs\/rules\/tests\.md points at nothing/);
  assert.deepEqual(brokenLinks("AGENTS.md", "```\n[a](nothing.md)\n```", exists), []);
});

test("a reference by file and title must name a heading or a rule", () => {
  const files = new Map([
    ["AGENTS.md", "## Checks are never bypassed\n"],
    ["docs/rules/code.md", "## Module layout\n- **Split by dependency too, not only by domain**, as the course does\n"],
    ["docs/rules/README.md", "## Where each rule went\n"],
  ]);
  const known = knownTitles(files);
  assert.equal(known.has("checks are never bypassed"), true);
  assert.equal(known.has("where each rule went"), true, "the index of the rules is read too");
  assert.equal(known.has("gone"), false);
  const text = [
    "AGENTS.md, « Checks are never bypassed »",
    "docs/rules/code.md, « Module layout »",
    "docs/rules/code.md, « Split by dependency too »",
    "crates/a/AGENTS.md's « Module layout »",
    ["AGENTS.md,", "« Gone »"].join(" "), // not one literal: the check reads this file too
  ].join("\n");
  const found = brokenReferences("x.rs", text, known);
  assert.deepEqual(found, ["x.rs:5: « Gone » names no heading or rule of the rule files"]);
});

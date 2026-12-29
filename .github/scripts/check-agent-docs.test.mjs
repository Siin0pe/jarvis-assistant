import assert from "node:assert/strict";
import test from "node:test";

import {
  MAX_BULLET_CHARS,
  ROOT_MAX_BYTES,
  brokenLinks,
  brokenReferences,
  budgetProblems,
  bulletProblems,
  chainProblems,
  commandProblems,
  decisionProblems,
  duplicateProblems,
  isRuleFile,
  indexProblems,
  knownTitles,
  lineCount,
  pairingProblems,
  pathProblems,
  rootProblems,
  ruleTitle,
} from "./check-agent-docs.mjs";

const lines = (count) => `${"line\n".repeat(count)}`;

test("the root passes at its byte limit and fails past it", () => {
  assert.deepEqual(rootProblems("a".repeat(ROOT_MAX_BYTES)), []);
  assert.equal(rootProblems("a".repeat(ROOT_MAX_BYTES + 1)).length, 1);
  assert.equal(rootProblems("é".repeat(ROOT_MAX_BYTES / 2 + 1)).length, 1);
  assert.match(rootProblems("a".repeat(ROOT_MAX_BYTES + 1))[0], /bytes/);
  assert.deepEqual(rootProblems("abc", 3), []);
  assert.equal(rootProblems("abcd", 3).length, 1);
});

test("counts lines as wc -l does, a last line without a newline included", () => {
  assert.equal(lineCount(""), 0);
  assert.equal(lineCount("a\nb"), 2);
  assert.equal(lineCount("a\nb\n"), 2);
});

test("a rule file stays within its byte ceiling and every ceiling names a file", () => {
  const files = new Map([
    ["docs/rules/tests.md", "é\n"],
    ["crates/a/AGENTS.md", "abc"],
    ["crates/a/CLAUDE.md", "@AGENTS.md\n"],
  ]);
  const maxBytes = new Map([
    ["docs/rules/tests.md", 3],
    ["crates/a/AGENTS.md", 3],
  ]);
  assert.deepEqual(budgetProblems(files, maxBytes), []);

  const past = new Map([["docs/rules/tests.md", 2], ["crates/a/AGENTS.md", 3]]);
  const found = budgetProblems(files, past);
  assert.equal(found.length, 1);
  assert.match(found[0], /docs\/rules\/tests\.md: 3 bytes, past its ceiling of 2/);

  const noCeiling = budgetProblems(files, new Map([["crates/a/AGENTS.md", 3]]));
  assert.equal(noCeiling.length, 1);
  assert.match(noCeiling[0], /docs\/rules\/tests\.md: no byte ceiling/);

  const stale = budgetProblems(files, new Map([...maxBytes, ["docs/rules/gone.md", 1]]));
  assert.equal(stale.length, 1);
  assert.match(stale[0], /docs\/rules\/gone\.md: listed in MAX_BYTES but no rule file/);
});

test("a bullet passes at the character limit and a table row is not a bullet", () => {
  const files = new Map([
    ["docs/rules/tests.md", `- ${"a".repeat(MAX_BULLET_CHARS - 2)}\n| ${"a".repeat(600)} |\n`],
    ["AGENTS.md", `\`\`\`\n- ${"a".repeat(600)}\n\`\`\`\n`],
  ]);
  assert.deepEqual(bulletProblems(files), []);
  const found = bulletProblems(new Map([["docs/rules/tests.md", `- **Rule**: ${"a".repeat(MAX_BULLET_CHARS)}\n`]]));
  assert.equal(found.length, 1);
  assert.match(found[0], /docs\/rules\/tests\.md:1: bullet of \d+ characters, past/);
});

test("a cited path exists from the root, the file's folder or a tracked suffix", () => {
  const allFiles = [
    "AGENTS.md",
    "docs/rules/code.md",
    "crates/jarvis-core/src/agent/claims.rs",
    "crates/jarvis-shell/src/lib/keys.ts",
    "tests/it/main.rs",
  ];
  const ok = [
    "`crates/jarvis-core/src`",
    "`agent/claims.rs`",
    "`src/lib/keys.ts`",
    "`tests/it/main.rs`",
    "`docs/rules/`",
    "`foo.rs`",
    "`foo/bar.rs`",
    "`x/windows.rs`",
    "`http://example.com/a`",
    "`/health`",
    "`Europe/Paris`",
  ].join(" ");
  assert.deepEqual(pathProblems("docs/rules/code.md", ok, { allFiles }), []);
  const found = pathProblems("docs/rules/code.md", "ok\n`agent/gone.rs` `config.toml` `crates/jarvis-core/src/gone.rs`", {
    allFiles,
  });
  assert.equal(found.length, 3);
  assert.match(found[0], /docs\/rules\/code\.md:2: cited path agent\/gone\.rs does not exist/);
  assert.match(found[1], /cited path config\.toml does not exist/);
  assert.match(found[2], /cited path crates\/jarvis-core\/src\/gone\.rs does not exist/);
  // A directory that only a build leaves on disk is not a cited path that exists.
  const built = pathProblems("docs/rules/code.md", "`.github/scripts/`", { allFiles, exists: () => true });
  assert.equal(built.length, 1);
});

test("an AGENTS.md chain stays within its byte budget", () => {
  const files = new Map([
    ["AGENTS.md", "a"],
    ["crates/AGENTS.md", "bc"],
    ["crates/a/AGENTS.md", "def"],
  ]);
  assert.deepEqual(chainProblems(files, 6), []);
  const found = chainProblems(files, 5);
  assert.equal(found.length, 1);
  assert.match(found[0], /crates\/a\/AGENTS\.md: its chain \(AGENTS\.md, crates\/AGENTS\.md, crates\/a\/AGENTS\.md\) weighs 6 bytes, past 5/);
  assert.deepEqual(chainProblems(new Map([["AGENTS.md", "a"], ["crates/b/AGENTS.md", "def"]]), 4), []);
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
  for (const path of ["CLAUDE.md", "README.md", "docs/architecture.md", "docs/rules/sub/x.md", "docs/setup.md"]) {
    assert.equal(isRuleFile(path), false, path);
  }
});

test("the root index cites every AGENTS.md below it", () => {
  const files = new Map([
    ["AGENTS.md", "index"],
    ["crates/a/AGENTS.md", "rules"],
    ["crates/b/AGENTS.md", "rules"],
  ]);
  const ok = "| A | [a/AGENTS.md](crates/a/AGENTS.md) |\n| B | [b/AGENTS.md](crates/b/AGENTS.md) |";
  assert.deepEqual(indexProblems(ok, files), []);
  const missing = "| A | [a/AGENTS.md](crates/a/AGENTS.md) |";
  assert.equal(indexProblems(missing, files).length, 1);
  assert.match(indexProblems(missing, files)[0], /index does not cite crates\/b\/AGENTS\.md/);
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
    ["AGENTS.md", "## Checks are never bypassed\n## How rules are kept\n"],
    ["docs/rules/code.md", "## Module layout\n- **Split by dependency too, not only by domain**, as the course does\n"],
  ]);
  const known = knownTitles(files);
  assert.equal(known.has("checks are never bypassed"), true);
  assert.equal(known.has("how rules are kept"), true, "headings of the root are read too");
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

test("Commands block verifies cited node files, globs and npm scripts", () => {
  const allFiles = [
    ".github/scripts/check-a.mjs",
    ".github/scripts/check-a.test.mjs",
    ".github/scripts/sub/check-b.test.mjs",
  ];
  const exists = (file) => allFiles.includes(file);
  const npmPackages = new Map([
    ["", { path: "package.json", scripts: { check: "x", build: "y", tauri: "z" } }],
    ["jarvis-shell", { path: "crates/jarvis-shell/package.json", scripts: { test: "t", "test:bench": "b" } }],
  ]);

  const valid = [
    "# AGENTS",
    "## Commands",
    "```sh",
    "cargo fmt --all",
    "npm run check   # typecheck",
    "npm run build",
    "npm run tauri dev",
    "npm test -w jarvis-shell",
    "npm run test:bench -w jarvis-shell",
    "node .github/scripts/check-a.mjs   # check",
    "node --test .github/scripts/check-a.test.mjs",
    'node --test ".github/scripts/**/*.test.mjs"',
    "```",
  ].join("\n");
  assert.deepEqual(commandProblems(valid, { exists, npmPackages, allFiles }), []);
});

test("Commands block fails on missing section, missing code block, or absent script", () => {
  const allFiles = [".github/scripts/check-a.test.mjs"];
  const exists = (file) => allFiles.includes(file);
  const npmPackages = new Map([
    ["", { path: "package.json", scripts: { check: "x" } }],
    ["jarvis-shell", { path: "crates/jarvis-shell/package.json", scripts: { test: "t" } }],
  ]);

  assert.match(commandProblems("# AGENTS\n", { exists, npmPackages, allFiles })[0], /missing.*Commands/);
  assert.match(
    commandProblems("## Commands\nno code block\n## Other\n", { exists, npmPackages, allFiles })[0],
    /missing or unclosed code block/,
  );

  const broken = [
    "## Commands",
    "```sh",
    "node .github/scripts/gone.mjs",
    "node --test .github/scripts/gone.test.mjs",
    'node --test ".github/scripts/missing/**/*.test.mjs"',
    "npm run ghost",
    "npm run ghost -w jarvis-shell",
    "npm test -w no-such-workspace",
    "npm run check --workspace=",
    "npm run check -w=",
    'npm run check -w ""',
    "```",
  ].join("\n");
  const found = commandProblems(broken, { exists, npmPackages, allFiles });
  assert.equal(found.length, 9);
  assert.match(found[0], /AGENTS\.md:3: node script \.github\/scripts\/gone\.mjs does not exist/);
  assert.match(found[1], /AGENTS\.md:4: node --test target \.github\/scripts\/gone\.test\.mjs does not exist/);
  assert.match(found[2], /AGENTS\.md:5: node --test glob \.github\/scripts\/missing\/\*\*\/\*\.test\.mjs matches no file/);
  assert.match(found[3], /AGENTS\.md:6: npm script "ghost" does not exist in package\.json/);
  assert.match(found[4], /AGENTS\.md:7: npm script "ghost" does not exist in crates\/jarvis-shell\/package\.json/);
  assert.match(found[5], /AGENTS\.md:8: npm workspace no-such-workspace does not exist/);
  assert.match(found[6], /AGENTS\.md:9: npm --workspace is missing a workspace name/);
  assert.match(found[7], /AGENTS\.md:10: npm -w is missing a workspace name/);
  assert.match(found[8], /AGENTS\.md:11: npm -w is missing a workspace name/);
});

test("two decisions never share a number", () => {
  const one = "docs/decisions/ADR-0184-one.md";
  const other = "docs/decisions/ADR-0184-other.md";
  const alone = ["docs/decisions/ADR-0185-alone.md", "docs/decisions/README.md", "docs/ADR-0184-elsewhere.md"];
  assert.deepEqual(decisionProblems([one, ...alone]), []);
  const found = decisionProblems([one, other, ...alone]);
  assert.equal(found.length, 1);
  assert.match(found[0], /^ADR-0184 .*ADR-0184-one\.md, .*ADR-0184-other\.md/);
});

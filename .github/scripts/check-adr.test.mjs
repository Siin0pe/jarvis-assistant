import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { MAX_DECISIONS, MAX_WORDS, decisionProblems, wordCount } from "./check-adr.mjs";
import { cleanGitEnv } from "./support/git-env.mjs";

// The check reads this file too: a number no decision has is never written whole.
const cite = (number, separator = "-") => `ADR${separator}${number}`;
const record = (number, slug = "one") => `docs/decisions/${cite(number)}-${slug}.md`;
const words = (count) => Array.from({ length: count }, () => "word").join(" ");
const decisions = (count) => new Map(Array.from({ length: count }, (_, index) => [record(1000 + index), "text"]));

test("twenty decisions pass, and the index is not one of them", () => {
  const files = decisions(MAX_DECISIONS).set("docs/decisions/README.md", "index");
  assert.deepEqual(decisionProblems(files), []);
});

test("a twenty-first file fails, with its name", () => {
  const found = decisionProblems(decisions(MAX_DECISIONS + 1));
  assert.equal(found.length, 1);
  assert.ok(found[0].startsWith(`${record(1000 + MAX_DECISIONS)}: decision 21`), found[0]);
});

test("a file without a number counts too", () => {
  const found = decisionProblems(decisions(MAX_DECISIONS).set("docs/decisions/zz-notes.md", "text"));
  assert.equal(found.length, 1);
  assert.match(found[0], /^docs\/decisions\/zz-notes\.md: decision 21/);
});

test("a decision past 250 words fails, with its name", () => {
  assert.equal(wordCount("## Decision\n\n- one  two\n"), 5);
  assert.deepEqual(decisionProblems(new Map([[record(1000), words(MAX_WORDS)]])), []);
  const found = decisionProblems(new Map([[record(1000), words(MAX_WORDS + 1)]]));
  assert.deepEqual(found, [`${record(1000)}: 251 words, at most 250: shorten it`]);
});

test("two decisions never share a number", () => {
  const found = decisionProblems(new Map([[record(1000), "a"], [record(1000, "other"), "b"]]));
  assert.equal(found.length, 1);
  assert.ok(found[0].includes(record(1000)) && found[0].includes(record(1000, "other")), found[0]);
});

test("a cited number that no decision has fails, with the file and line", () => {
  const files = new Map([
    [record(1000), `replaces ${cite(1001)}`],
    ["src/foo.rs", `// ${cite(1000)}\n// ${cite(1002)}, ${cite(1003, " ")}`],
  ]);
  assert.deepEqual(decisionProblems(files), [
    `${record(1000)}:1: ${cite(1001)} is cited and does not exist`,
    `src/foo.rs:2: ${cite(1002)} is cited and does not exist`,
    `src/foo.rs:2: ${cite(1003)} is cited and does not exist`,
  ]);
});

test("each number of a list or a range is a citation", () => {
  const lists = ["/", ", ", " and ", ", and ", " & ", " to ", "–"].map((separator) => `${cite(1000)}${separator}0999`);
  const files = new Map([[record(1000), "text"], ["notes.md", lists.join("\n")]]);
  assert.deepEqual(
    decisionProblems(files),
    lists.map((_, index) => `notes.md:${index + 1}: ${cite("0999")} is cited and does not exist`),
  );
});

test("the command fails on a repository that breaks a limit, and passes once mended", () => {
  const root = mkdtempSync(join(tmpdir(), "check-adr-"));
  const env = cleanGitEnv();
  const script = fileURLToPath(new URL("./check-adr.mjs", import.meta.url));
  const run = () => spawnSync(process.execPath, [script], { cwd: root, env, encoding: "utf8" });
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: root, env });
    mkdirSync(join(root, "docs/decisions"), { recursive: true });
    writeFileSync(join(root, record(1000)), "text");
    writeFileSync(join(root, "notes.md"), `see ${cite(1001)}`);
    const broken = run();
    assert.equal(broken.status, 1);
    assert.ok(broken.stderr.includes(`notes.md:1: ${cite(1001)}`), broken.stderr);
    writeFileSync(join(root, "notes.md"), `see ${cite(1000)}`);
    assert.equal(run().status, 0);
    writeFileSync(join(root, record(1000, "binary")), "a\0b");
    assert.equal(run().status, 1, "a binary file of the folder still counts");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

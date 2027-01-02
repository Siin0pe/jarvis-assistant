import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { workspaceVersion } from "./check-release-version.mjs";
import { notesForVersion, parseNotes, stepOutput } from "./release-notes.mjs";

const FILE = `# Release notes

Introduction, read by no release.

## 0.2.0

- Reminders also ring at start.

## 0.2.0-beta.1

- First test version.
- Second line.
`;

test("a version's notes are its section, without the heading or the blank lines around", () => {
  assert.equal(notesForVersion(FILE, "0.2.0"), "- Reminders also ring at start.");
  assert.equal(
    notesForVersion(FILE, "0.2.0-beta.1"),
    "- First test version.\n- Second line.",
  );
});

test("the introduction belongs to no release", () => {
  assert.deepEqual([...parseNotes(FILE).keys()], ["0.2.0", "0.2.0-beta.1"]);
});

test("a version without a section stops the release", () => {
  assert.throws(() => notesForVersion(FILE, "0.3.0"), /no section "## 0\.3\.0"/);
  assert.throws(() => notesForVersion("# Release notes\n", "0.2.0"), /no section/);
});

test("an empty section stops the release", () => {
  assert.throws(() => notesForVersion("## 0.2.0\n\n\n## 0.1.0\n- x\n", "0.2.0"), /is empty/);
});

test("a heading that is not an app version, or a version written twice, is refused", () => {
  assert.throws(() => parseNotes("## Unreleased\n- x\n"), /line 1: heading "Unreleased"/);
  assert.throws(() => parseNotes("## v0.2.0\n- x\n"), /expected X\.Y\.Z/);
  assert.throws(() => parseNotes("## 0.2.0\n- x\n## 0.2.0\n- y\n"), /line 3: version 0\.2\.0 has a second section/);
});

test("CRLF line endings read as LF", () => {
  assert.equal(notesForVersion("## 0.2.0\r\n- a\r\n- b\r\n", "0.2.0"), "- a\n- b");
});

test("the step output carries the notes between two delimiters", () => {
  assert.equal(stepOutput("notes", "- a\n- b", "EOF_x"), "notes<<EOF_x\n- a\n- b\nEOF_x\n");
  assert.match(stepOutput("notes", "- a"), /^notes<<(EOF_[0-9a-f]{32})\n- a\n\1\n$/);
  assert.throws(() => stepOutput("notes", "- a\nEOF_x\n- b", "EOF_x"), /contains its delimiter/);
});

test("the repository's notes file parses", () => {
  parseNotes(readFileSync(new URL("../../RELEASE_NOTES.md", import.meta.url), "utf8"));
});

test("the newest section of the repository's notes is the app version", () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const [newest] = parseNotes(read("../../RELEASE_NOTES.md")).keys();
  assert.equal(newest, workspaceVersion(read("../../Cargo.toml")));
});

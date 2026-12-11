// Proves that a reorganisation of the agent files lost no rule: every line of
// the former `AGENTS.md` (a git ref, `origin/main` by default) is found in the
// files that hold the rules now, exactly as many times as it was written, and
// the few lines that were edited on purpose are listed in `EDITS`, each with
// its reason (JAR-309, ADR-0075).
//
//   node .github/scripts/check-agent-docs/compare-rules.mjs [ref] [--table]
//
// `--table` prints the map « old rule → new place » as Markdown.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { isRuleFile } from "../check-agent-docs.mjs";

/** The link targets change when a file moves, the words do not: `[label](target)` → `label`. */
export function plain(line) {
  return line.replace(/\[([^\]]*)\]\(([^)\s]+)\)/g, "$1").replace(/\s+$/, "");
}

/**
 * The lines edited on purpose when the rules moved: `[old text, new text, why]`.
 * Applied to the old line (links already reduced to their labels) before it is
 * looked for, so any other change of a rule is reported as a loss.
 */
export const EDITS = [
  ["the section of docs/architecture.md for the part you touch", "the part of docs/architecture.md you touch (an index: one file per part)", "architecture.md is split into one file per part"],
  ["Each item points to the rules below that it sums up.", "Each item sums up rules kept in the files of the index.", "the rules are no longer below"],
  ["**Numbers**: from the table below or the specification", "**Numbers**: from docs/rules/numbers.md or the specification", "the table moved"],
  ["the graph is in `docs/architecture.md`", "the graph is in `docs/architecture/overview.md`", "architecture.md is split"],
  [
    "**Recorded**: `docs/architecture.md`, the ADRs and this file change in the same pull request; a lesson becomes a rule below.",
    "**Recorded**: the part of `docs/architecture/`, the ADRs and the rule files change in the same pull request; a lesson becomes a rule (how).",
    "architecture.md is split; the rules are in several files",
  ],
  ["update the status of what you built in `docs/architecture.md` (\"planned\"", "update the status of what you built in its part of `docs/architecture/` (\"planned\"", "architecture.md is split into one file per part"],
  ["Each rule below was violated by generated code once. Check your change against all of them.", "Each rule in those files was violated by generated code once. Check your change against all of those that apply.", "the rules are in several files, and only those of the zone apply"],
  ["**Add to this list yourself, without being asked.** In the same change, add one line here when you:", "**Add to the rules yourself, without being asked.** In the same change, add one line to the right file when you:", "there is no single list"],
  [
    "merge it into an existing rule when one covers it.",
    "merge it into an existing rule when one covers it. Put it in the file of its zone or theme (where); `node .github/scripts/check-agent-docs.mjs` fails on a rule written twice.",
    "where a new rule goes, and the check that guards it",
  ],
  ["The lessons below that cite macOS CI date from", "The lessons in the rule files that cite macOS CI date from", "the rules are in several files"],
];

/** The lines of the former file that carry content: no blank line, heading or code fence. */
export function units(text) {
  const found = [];
  let fenced = false;
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("```")) fenced = !fenced;
    if (fenced || line.startsWith("```") || line.trim() === "" || /^#{1,6}\s/.test(line)) return;
    found.push({ line: index + 1, text: line });
  });
  return found;
}

/** The bold title of a rule line, or its first words. */
export function label(text) {
  const match = /\*\*(.+?)\*\*/.exec(text);
  return (match === null ? plain(text).slice(0, 60) : match[1]).replace(/\|/g, "\\|");
}

/**
 * Where each unit of `old` is now: `{ unit, places: ["file:line"…], edited }`,
 * with `places` holding as many entries as the unit needs.
 */
export function locate(old, now) {
  const index = new Map();
  for (const [path, text] of now) {
    text.split("\n").forEach((line, i) => {
      const key = plain(line);
      if (key.trim() === "") return;
      index.set(key, [...(index.get(key) ?? []), `${path}:${i + 1}`]);
    });
  }
  const used = new Map();
  return units(old).map((unit) => {
    let key = plain(unit.text);
    let edited = null;
    for (const [from, to, why] of EDITS) {
      if (key.includes(from)) {
        key = key.replace(from, to);
        edited = why;
      }
    }
    const all = index.get(key) ?? [];
    const taken = used.get(key) ?? 0;
    used.set(key, taken + 1);
    return { unit, places: all[taken] === undefined ? [] : [all[taken]], edited };
  });
}

/** The units that have no place in the new files. */
export function lost(located) {
  return located.filter((entry) => entry.places.length === 0);
}

function git(ref, path) {
  return execFileSync("git", ["show", `${ref}:${path}`], { encoding: "utf8", maxBuffer: 1 << 28 });
}

function currentFiles() {
  const paths = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0 && existsSync(path) && isRuleFile(path));
  return new Map(paths.map((path) => [path, readFileSync(path, "utf8")]));
}

function main() {
  const args = process.argv.slice(2);
  const ref = args.find((arg) => !arg.startsWith("--")) ?? "origin/main";
  const located = locate(git(ref, "AGENTS.md"), currentFiles());
  if (args.includes("--table")) {
    console.log("| Line | Rule | Now at |\n|---:|---|---|");
    for (const { unit, places, edited } of located) {
      console.log(`| ${unit.line} | ${label(unit.text)} | ${places.join(", ") || "**lost**"}${edited ? ` (edited: ${edited})` : ""} |`);
    }
    return;
  }
  const missing = lost(located);
  if (missing.length > 0) {
    for (const { unit } of missing) console.error(`${ref}:AGENTS.md:${unit.line}: no longer found: ${label(unit.text)}`);
    process.exit(1);
  }
  const edited = located.filter((entry) => entry.edited !== null);
  console.log(`${located.length} lines of ${ref}:AGENTS.md, each found once in the new files; ${edited.length} edited on purpose`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}

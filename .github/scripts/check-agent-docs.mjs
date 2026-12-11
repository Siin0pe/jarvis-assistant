// Keeps the files that agents read short, paired and free of duplicates
// (AGENTS.md, « Where the rules are »; ADR-0075):
//
// - the root `AGENTS.md` stays under `ROOT_MAX_LINES` lines: it is loaded in
//   every session, so each line there costs on every task;
// - every `AGENTS.md` below the root has, beside it, a `CLAUDE.md` that holds
//   `@AGENTS.md` and nothing else, so Claude Code reads the same rules;
// - no rule is written twice: a rule is a bullet that opens with a bold title,
//   and a title found in two places (or twice in one file) fails the check;
//   a bullet without a title is caught only when copied whole;
// - every relative link of these files points at a file that exists, and
//   every reference to a heading or rule by its title (the file's name, then
//   the title between guillemets) names one that exists.
//
// There is no list of exceptions: a duplicate is merged, or one of the two
// rules is made specific, never listed.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { posix } from "node:path";
import { fileURLToPath } from "node:url";

/** The most lines the root `AGENTS.md` may have. */
export const ROOT_MAX_LINES = 200;

/** A bullet without a bold title this long, found twice, is a copied rule. */
export const MIN_COPY = 40;

/** The text of a `CLAUDE.md` that imports the `AGENTS.md` beside it. */
export const IMPORT_LINE = "@AGENTS.md";

/** Every file of the rules: the root, the per-folder ones and the theme files. */
export function isRuleFile(path) {
  return path === "AGENTS.md" || path.endsWith("/AGENTS.md") || /^docs\/rules\/[^/]+\.md$/.test(path);
}

/** The bold title that opens a rule (`- **title**: …`), or `null`. */
export function ruleTitle(line) {
  const match = /^\s*(?:-|\d+\.)\s+\*\*(.+?)\*\*/.exec(line);
  return match === null ? null : match[1].trim();
}

/** The number of lines of `text`, a last line without `\n` included. */
export function lineCount(text) {
  if (text.length === 0) return 0;
  const breaks = text.split("\n").length - 1;
  return text.endsWith("\n") ? breaks : breaks + 1;
}

/** What is wrong with the root file `text`. */
export function rootProblems(text, max = ROOT_MAX_LINES) {
  const lines = lineCount(text);
  return lines < max ? [] : [`AGENTS.md: ${lines} lines, it must stay under ${max}: move rules into a zone or theme file`];
}

/** What is wrong with the pairing of `AGENTS.md` and `CLAUDE.md` files. `files` maps a path to its text. */
export function pairingProblems(files) {
  const found = [];
  for (const path of [...files.keys()].sort()) {
    if (path === "AGENTS.md" || !path.endsWith("/AGENTS.md")) continue;
    const claude = `${path.slice(0, -"AGENTS.md".length)}CLAUDE.md`;
    if (!files.has(claude)) {
      found.push(`${path}: no ${claude} beside it, which must hold \`${IMPORT_LINE}\``);
    } else if (files.get(claude).trim() !== IMPORT_LINE) {
      found.push(`${claude}: must hold \`${IMPORT_LINE}\` and nothing else`);
    }
  }
  for (const path of [...files.keys()].sort()) {
    if (!path.endsWith("/CLAUDE.md")) continue;
    const agents = `${path.slice(0, -"CLAUDE.md".length)}AGENTS.md`;
    if (!files.has(agents)) found.push(`${path}: no ${agents} beside it to import`);
  }
  return found;
}

/** The rules written twice in the rule files `files` (path → text). */
export function duplicateProblems(files) {
  const places = new Map();
  const add = (key, place) => places.set(key, [...(places.get(key) ?? []), place]);
  for (const [path, text] of files) {
    if (!isRuleFile(path) || path === "docs/rules/README.md") continue;
    let fenced = false;
    text.split("\n").forEach((line, index) => {
      if (line.startsWith("```")) fenced = !fenced;
      if (fenced) return;
      const place = `${path}:${index + 1}`;
      const title = ruleTitle(line);
      if (title !== null) add(title.toLowerCase(), place);
      // A bullet without a bold title is a rule too: it is caught when copied whole.
      else if (/^\s*(?:-|\d+\.)\s/.test(line) && line.trim().length >= MIN_COPY) add(`line:${line.trim().toLowerCase()}`, place);
    });
  }
  return [...places.entries()]
    .filter(([, where]) => where.length > 1)
    .map(([key, where]) => `rule « ${key.startsWith("line:") ? `${key.slice(5, 70)}…` : key} » is written ${where.length} times (${where.join(", ")}): keep one`);
}

/** The relative links of `text` that point at a file missing from `exists`. */
export function brokenLinks(path, text, exists) {
  const found = [];
  const base = posix.dirname(path);
  let fenced = false;
  text.split("\n").forEach((line, index) => {
    if (line.startsWith("```")) fenced = !fenced;
    if (fenced) return;
    for (const match of line.matchAll(/\]\(([^)\s]+)\)/g)) {
      const target = match[1];
      if (/^(https?:|mailto:|#)/.test(target) || target.includes("::")) continue;
      const file = posix.normalize(posix.join(base, target.split("#")[0]));
      if (!exists(file)) found.push(`${path}:${index + 1}: link to ${target} points at nothing`);
    }
  });
  return found;
}

/**
 * The references of `text` that name a rule file and a title between guillemets
 * whose title is not the start of a heading or a rule title of `known`.
 */
export function brokenReferences(path, text, known) {
  const found = [];
  text.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(/(?:AGENTS|docs\/rules\/[a-z-]+)\.md[`']?s?,?\s*\(?«\s*([^»]+?)\s*»/g)) {
      const wanted = match[1].toLowerCase();
      if (![...known].some((title) => title.startsWith(wanted))) found.push(`${path}:${index + 1}: « ${match[1]} » names no heading or rule of the rule files`);
    }
  });
  return found;
}

/** The headings and rule titles (lower case) of the rule files. */
export function knownTitles(files) {
  const known = new Set();
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    for (const line of text.split("\n")) {
      const heading = /^#{1,6}\s+(.+?)\s*$/.exec(line);
      if (heading !== null) known.add(heading[1].toLowerCase());
      const title = ruleTitle(line);
      if (title !== null) known.add(title.toLowerCase());
    }
  }
  return known;
}

function tracked() {
  const paths = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0 && existsSync(path));
  return paths;
}

function main() {
  const all = tracked();
  const files = new Map();
  for (const path of all) {
    if (/(^|\/)(AGENTS|CLAUDE)\.md$/.test(path) || isRuleFile(path)) files.set(path, readFileSync(path, "utf8"));
  }
  if (!files.has("AGENTS.md")) {
    console.error("AGENTS.md: missing");
    process.exit(1);
  }
  const exists = (file) => existsSync(file);
  const known = knownTitles(files);
  const found = [...rootProblems(files.get("AGENTS.md")), ...pairingProblems(files), ...duplicateProblems(files)];
  for (const [path, text] of files) {
    if (!isRuleFile(path)) continue;
    found.push(...brokenLinks(path, text, exists), ...brokenReferences(path, text, known));
  }
  // References from the other files of the repository (scripts, workflows, Rust, Svelte).
  for (const path of all) {
    if (files.has(path) || /^(vendor\/|docs\/refactor-grid\.md$|docs\/decisions\/|package-lock\.json$)/.test(path)) continue;
    if (!/\.(mjs|rs|ts|svelte|toml|yml|md)$/.test(path)) continue;
    found.push(...brokenReferences(path, readFileSync(path, "utf8"), known));
  }
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  const rules = [...files].filter(([path]) => isRuleFile(path)).length;
  console.log(`${rules} rule files, the root under ${ROOT_MAX_LINES} lines, every AGENTS.md paired, no rule twice`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}

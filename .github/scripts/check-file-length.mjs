// Fails when a Rust source file or a HUD source file (`.ts` / `.svelte`,
// excluding generated protocol bindings and test files) passes 800 lines
// (docs/rules/code.md, « Module layout »: split it as soon as it gets there),
// and when an exception of `ALLOWED` no longer applies (the file is shorter,
// or gone): an exception that no longer applies is removed, as `#[expect]`
// reports a lint that no longer fires. Files are the ones git tracks, so
// `target/` and `node_modules/` are never read.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The most lines a source file may have (ADR-0150). */
export const MAX_LINES = 800;

/**
 * Files allowed past `MAX_LINES`, each with its reason (AGENTS.md, « Checks
 * are never bypassed »):
 * `{ path: "crates/x/src/y.rs", reason: "…" }`. None today.
 */
export const ALLOWED = [];

/**
 * Folders whose files are not checked: vendored code stays as upstream wrote
 * it (ADR-0042), and generated protocol bindings come from ts-rs.
 */
export const EXCLUDED = ["vendor/", "crates/jarvis-shell/src/lib/protocol/"];

/** The paths of `paths` this check reads: those outside `EXCLUDED` and not HUD tests. */
export function checked(paths, excluded = EXCLUDED) {
  return paths.filter(
    (path) =>
      !excluded.some((folder) => path.startsWith(folder)) &&
      !/\.test\.(?:ts|svelte)$/.test(path),
  );
}

/** The number of lines of `text`, a last line without `\n` included. */
export function lineCount(text) {
  if (text.length === 0) return 0;
  const breaks = text.split("\n").length - 1;
  return text.endsWith("\n") ? breaks : breaks + 1;
}

/**
 * What is wrong with `files` (`[{ path, lines }]`) given `allowed`: the
 * files too long, and the exceptions that no longer apply.
 */
export function problems(files, allowed = ALLOWED, max = MAX_LINES) {
  const found = [];
  for (const { path, lines } of files) {
    if (lines > max && !allowed.some((entry) => entry.path === path)) {
      found.push(`${path}: ${lines} lines, past ${max}: split it (docs/rules/code.md, « Module layout »)`);
    }
  }
  for (const { path } of allowed) {
    const file = files.find((candidate) => candidate.path === path);
    if (file === undefined || file.lines <= max) {
      found.push(`${path}: listed in ALLOWED but not past ${max} lines: remove the entry`);
    }
  }
  return found;
}

function trackedSourceFiles() {
  return execFileSync(
    "git",
    [
      "ls-files",
      "-z",
      "--",
      "*.rs",
      "crates/jarvis-shell/src/*.ts",
      "crates/jarvis-shell/src/*.svelte",
      "crates/jarvis-shell/src/**/*.ts",
      "crates/jarvis-shell/src/**/*.svelte",
    ],
    { encoding: "utf8" },
  )
    .split("\0")
    .filter((path) => path.length > 0);
}

function main() {
  const files = checked(trackedSourceFiles()).map((path) => ({ path, lines: lineCount(readFileSync(path, "utf8")) }));
  const found = problems(files);
  if (found.length > 0) {
    for (const problem of found) console.error(problem);
    process.exit(1);
  }
  console.log(`${files.length} source files (Rust and HUD), none past ${MAX_LINES} lines`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}

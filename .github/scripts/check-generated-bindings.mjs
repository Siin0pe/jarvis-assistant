// Fails when the TypeScript bindings generated from `jarvis-protocol` are not
// committed (ADR-0006). `git diff --exit-code` alone misses a NEW binding: it
// is untracked, so the diff stays empty and the local CI passes while GitHub's
// `git status --porcelain` fails (JAR-249). The whole folder is read, untracked
// files included.

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** The bindings `cargo test` regenerates (`jarvis-protocol`'s `ts-rs`). */
export const FOLDER = "crates/jarvis-shell/src/lib/protocol/";

/**
 * What is wrong with `output`, the porcelain status of the bindings folder:
 * `null` when nothing changed, else the changed paths.
 */
export function check(output) {
  const changes = output.trim();
  if (changes.length === 0) return null;
  return `${FOLDER} changed but not committed:\n${changes}`;
}

function main() {
  // Paths are relative to the repository root, wherever the script runs.
  const root = execFileSync("git", ["rev-parse", "--show-toplevel"], {
    encoding: "utf8",
  }).trim();
  const output = execFileSync(
    "git",
    ["-C", root, "status", "--porcelain", "--untracked-files=all", "--", FOLDER],
    { encoding: "utf8" },
  );
  const problem = check(output);
  if (problem !== null) {
    console.error(problem);
    console.error("Commit the regenerated bindings (ADR-0006).");
    process.exit(1);
  }
  console.log(`${FOLDER}: generated bindings unchanged`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}

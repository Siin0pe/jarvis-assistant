// The workspace's `cargo metadata`, as the checking scripts read it.
//
// A leaf: it imports no sibling. The four checks that judge the manifests or
// the module graph each parsed the same command until JAR-288 (AGENTS.md,
// « Module layout »: a helper used by several files lives once).
//
// `--locked` for the checks that judge what a build would use (the Tauri
// versions, the pre-releases): a lockfile that differs from the manifests is
// then refused instead of read. `--no-deps` for the module checks
// (`check-module-cycles.mjs`, `check-crate-responsibilities.mjs`), which only
// need the workspace's own packages and targets.

import { execFileSync } from "node:child_process";

/**
 * Runs `cargo metadata` and parses its JSON.
 *
 * @param {{ locked?: boolean, noDeps?: boolean }} options `locked` passes
 * `--locked`; `noDeps` passes `--no-deps`.
 * @returns {object} The metadata: `packages`, `workspace_members` and the rest.
 * @throws {Error} When cargo fails, or when its output is not JSON.
 */
export function cargoMetadata({ locked = false, noDeps = false } = {}) {
  const args = ["metadata", "--format-version", "1"];
  if (noDeps) {
    args.push("--no-deps");
  }
  if (locked) {
    args.push("--locked");
  }
  return JSON.parse(execFileSync("cargo", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }));
}

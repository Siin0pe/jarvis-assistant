// ADR-0250: no dependency of `[dependencies]` that no source names, read by
// cargo-machete 0.10.1. Its `ignored` lists are refused, not read: the tool
// drops an analysis with no unused dependency before it prints it
// (https://github.com/bnjbvr/cargo-machete/blob/v0.10.1/src/main.rs), so an
// entry that no longer applies would never show. `--with-metadata` is left
// out: it resolves every workspace again for renames the sources already
// show, and it would judge the build dependencies without reading
// `build.rs`. So the tool reads `[dependencies]` only: development, build and
// `[target.….dependencies]` entries are not judged.
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { cargoMetadata } from "./cargo-metadata.mjs";

/** `vendor/` is other people's code, `.claude/` holds other worktrees. */
export const MACHETE_ARGUMENTS = ["machete", "--skip-target-dir", "--skip", "vendor", "--skip", ".claude", "."];

/** Where `cargo metadata` shows a cargo-machete table: the workspace and its members. */
export function macheteTables({ metadata, packages }) {
  const tables = [["[workspace.metadata]", metadata], ...packages.map((pkg) => [pkg.name, pkg.metadata])];
  return tables.filter(([, table]) => table?.["cargo-machete"] !== undefined).map(([owner]) => owner);
}

/**
 * Why a run of cargo-machete does not pass, or `undefined`. A manifest it
 * cannot read is only printed, and the run still exits 0.
 */
export function macheteFailure({ status, stderr }) {
  if (stderr.includes("error when handling")) return "cargo-machete could not read a manifest";
  if (status === 1) return "unused dependencies: remove them from their manifest";
  if (status !== 0) return "cargo-machete failed (missing? cargo install cargo-machete@0.10.1 --locked)";
  return undefined;
}

function main() {
  const tables = macheteTables(cargoMetadata({ locked: true, noDeps: true }));
  if (tables.length > 0) {
    throw new Error(`no cargo-machete exception is allowed (ADR-0250), remove the table of:\n- ${tables.join("\n- ")}`);
  }
  const run = spawnSync("cargo", MACHETE_ARGUMENTS, { encoding: "utf8", stdio: ["ignore", "inherit", "pipe"] });
  if (run.error) throw run.error;
  process.stderr.write(run.stderr);
  const failure = macheteFailure(run);
  if (failure) throw new Error(failure);
}

const isDirectRun =
  process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isDirectRun) {
  try {
    main();
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}

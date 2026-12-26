// ADR-0164: every workspace crate that declares features builds with each of
// them alone, with none and with its defaults (`cargo hack --each-feature`,
// cargo-hack 0.6.48). Two passes: the libraries and binaries alone, where no
// development dependency can turn a missing feature on, then every target,
// for the tests that need a feature and do not say so
// (docs/rules/build-and-docs.md, « Dependencies »; docs/rules/tests.md).
// A warning fails: `build.warnings` does it without rebuilding the
// dependencies, as `RUSTFLAGS` would.
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { cargoMetadata } from "./cargo-metadata.mjs";

/** The workspace's crates that declare a feature, so a new one needs no list. */
export function cratesWithFeatures(packages) {
  return packages.filter(({ features }) => Object.keys(features).length > 0).map(({ name }) => name);
}

/** The two `cargo` commands that check `crates`. */
export function passes(crates) {
  const libraries = ["hack", "check", ...crates.flatMap((name) => ["-p", name]), "--each-feature", "--locked"];
  return [libraries, [...libraries, "--all-targets"]];
}

function main() {
  const crates = cratesWithFeatures(cargoMetadata({ locked: true, noDeps: true }).packages);
  // With no `-p`, cargo-hack would check nothing it was meant to.
  if (crates.length === 0) throw new Error("no crate declares a feature: the manifests were not read");
  for (const args of passes(crates)) {
    console.log(`cargo ${args.join(" ")}`);
    const run = spawnSync("cargo", args, { stdio: "inherit", env: { ...process.env, CARGO_BUILD_WARNINGS: "deny" } });
    if (run.error) throw run.error;
    if (run.status !== 0) {
      throw new Error("a crate does not build with its features (cargo-hack missing? cargo install cargo-hack@0.6.48 --locked)");
    }
  }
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

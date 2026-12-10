import assert from "node:assert/strict";
import test from "node:test";

import {
  featureCrates,
  parseMacheteOutput,
  unusedDependencies,
  versionMismatch,
  versionOf,
} from "./check-dependencies.mjs";

/** `cargo metadata`'s two workspace members, and one external package. */
const METADATA = {
  workspace_members: ["path+file:///repo#jarvis-protocol@0.1.0", "path+file:///repo#jarvis-core@0.1.0"],
  packages: [
    {
      id: "path+file:///repo#jarvis-protocol@0.1.0",
      name: "jarvis-protocol",
      manifest_path: "/repo/crates/jarvis-protocol/Cargo.toml",
      features: { mock: ["dep:parking_lot"] },
    },
    {
      id: "path+file:///repo#jarvis-core@0.1.0",
      name: "jarvis-core",
      manifest_path: "/repo/crates/jarvis-core/Cargo.toml",
      features: {},
    },
    {
      id: "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.229",
      name: "serde",
      manifest_path: "/cargo/serde-1.0.229/Cargo.toml",
      features: { default: [], std: [] },
    },
  ],
};

test("a report without a crate says nothing", () => {
  // cargo-machete prints `{}` when it finds no unused dependency (its
  // `src/printers/json.rs`).
  assert.deepEqual(unusedDependencies({}), []);
  assert.deepEqual(unusedDependencies({ crates: [] }), []);
});

test("an unused dependency names its crate and the dependency", () => {
  const report = {
    crates: [
      {
        package_name: "jarvis-model",
        manifest_path: "/repo/crates/jarvis-model/Cargo.toml",
        unused: ["thiserror"],
        ignored_used: [],
      },
    ],
  };
  assert.deepEqual(unusedDependencies(report), [
    "jarvis-model: thiserror is declared but no source names it",
  ]);
});

test("an unused build dependency is reported too", () => {
  // 0.10.1's report has only `unused` (its source leaves build dependencies
  // as a TODO), but its README documents `unused_build`: read it, so a later
  // release's finding is not missed.
  const report = {
    crates: [{ package_name: "jarvis-voice", unused: [], unused_build: ["cc"], ignored_used: [] }],
  };
  assert.deepEqual(unusedDependencies(report), [
    "jarvis-voice: cc is declared but no source names it",
  ]);
});

test("an ignore that no longer suppresses anything is reported", () => {
  // ADR-0041: an exception that no longer applies must fail the check.
  const report = {
    crates: [
      {
        package_name: "jarvis-core",
        unused: [],
        ignored_used: ["parking_lot"],
      },
    ],
  };
  const found = unusedDependencies(report);
  assert.equal(found.length, 1);
  assert.match(found[0], /jarvis-core: parking_lot is in cargo-machete's ignored list but is used/);
  assert.match(found[0], /remove the entry/);
});

test("only a workspace member that declares a feature is hacked", () => {
  // The external serde declares features; cargo-hack must not run on it.
  assert.deepEqual(featureCrates(METADATA), [
    { name: "jarvis-protocol", manifestPath: "/repo/crates/jarvis-protocol/Cargo.toml" },
  ]);
});

test("metadata without workspace_members fails closed", () => {
  // A check that cannot read what it verifies reports an error, never "no
  // feature to check" (AGENTS.md, « A stored value Jarvis cannot read »).
  assert.throws(() => featureCrates({ packages: [] }), /workspace_members/);
  assert.throws(() => featureCrates(null), /workspace_members/);
  assert.throws(() => featureCrates({ workspace_members: [], packages: null }), /packages/);
});

test("a report whose lists are not lists fails closed", () => {
  assert.throws(() => unusedDependencies({ crates: "jarvis-core" }), /not a list/);
  assert.throws(
    () => unusedDependencies({ crates: [{ package_name: "jarvis-core", unused: "thiserror" }] }),
    /not a list/,
  );
});

test("a tool version is the last word of its output", () => {
  assert.equal(versionOf("0.10.1\n"), "0.10.1");
  assert.equal(versionOf("cargo-hack 0.6.48\n"), "0.6.48");
});

test("another tool version is refused, with what installed it", () => {
  assert.equal(versionMismatch("cargo-machete", "0.10.1\n", "0.10.1"), null);
  const wrong = versionMismatch("cargo-machete", "0.9.2\n", "0.10.1");
  assert.match(wrong, /cargo-machete 0\.9\.2/);
  assert.match(wrong, /is not the checked 0\.10\.1/);
  assert.match(wrong, /cargo install cargo-machete@0\.10\.1 --locked/);
});

test("an unreadable cargo-machete report is an error", () => {
  assert.deepEqual(parseMacheteOutput("{}\n"), {});
  assert.throws(() => parseMacheteOutput("not json"), /JSON/);
  assert.throws(() => parseMacheteOutput("[]"), /JSON object/);
});

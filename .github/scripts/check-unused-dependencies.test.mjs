import assert from "node:assert/strict";
import test from "node:test";

import { MACHETE_ARGUMENTS, macheteFailure, macheteTables } from "./check-unused-dependencies.mjs";

test("a clean run passes", () => {
  assert.equal(macheteFailure({ status: 0, stderr: "" }), undefined);
});

test("an unused dependency, a missing tool and a killed run fail", () => {
  assert.match(macheteFailure({ status: 1, stderr: "" }), /unused dependencies/);
  assert.match(macheteFailure({ status: 101, stderr: "no such command" }), /failed/);
  assert.match(macheteFailure({ status: null, stderr: "" }), /failed/);
});

test("a manifest cargo-machete could not read fails a run that exits 0", () => {
  const stderr = "error when handling ./crates/a/Cargo.toml: TOML parse error\n";
  assert.match(macheteFailure({ status: 0, stderr }), /could not read/);
});

test("finds the cargo-machete table of the workspace and of a member", () => {
  const metadata = {
    metadata: { "cargo-machete": { ignored: ["serde"] } },
    packages: [
      { name: "clean", metadata: null },
      { name: "other", metadata: { docs: {} } },
      { name: "hiding", metadata: { "cargo-machete": { ignored: [] } } },
    ],
  };
  assert.deepEqual(macheteTables(metadata), ["[workspace.metadata]", "hiding"]);
  assert.deepEqual(macheteTables({ metadata: null, packages: [] }), []);
});

test("vendored code and other worktrees are skipped", () => {
  assert.equal(MACHETE_ARGUMENTS.join(" "), "machete --skip-target-dir --skip vendor --skip .claude .");
});

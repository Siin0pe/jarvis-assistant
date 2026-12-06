import assert from "node:assert/strict";
import test from "node:test";

import { isPrerelease, lockedPackages, refusedPrereleases } from "./check-prereleases.mjs";

const LOCK = `version = 4

[[package]]
name = "ort"
version = "2.0.0-rc.15"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "toml_edit"
version = "0.25.21+spec-1.1.0"

[[package]]
name = "serde"
version = "1.0.229"
`;

test("reads every package of a Cargo.lock", () => {
  assert.deepEqual(lockedPackages(LOCK), [
    { name: "ort", version: "2.0.0-rc.15" },
    { name: "toml_edit", version: "0.25.21+spec-1.1.0" },
    { name: "serde", version: "1.0.229" },
  ]);
});

test("build metadata is not a pre-release", () => {
  assert.equal(isPrerelease("0.25.21+spec-1.1.0"), false);
  assert.equal(isPrerelease("1.0.4+wasi-0.2.12"), false);
  assert.equal(isPrerelease("2.0.0-rc.15"), true);
  assert.equal(isPrerelease("1.0.0-alpha+build"), true);
});

test("allows ADR-0040's exception only", () => {
  assert.deepEqual(refusedPrereleases(lockedPackages(LOCK)), []);
});

test("refuses another pre-release", () => {
  const lock = `${LOCK}\n[[package]]\nname = "tokio"\nversion = "2.0.0-beta.1"\n`;
  assert.deepEqual(refusedPrereleases(lockedPackages(lock)), ["tokio 2.0.0-beta.1"]);
});

test("refuses the exception at another release candidate", () => {
  const lock = LOCK.replace("2.0.0-rc.15", "2.0.0-rc.16");
  assert.deepEqual(refusedPrereleases(lockedPackages(lock)), ["ort 2.0.0-rc.16"]);
});

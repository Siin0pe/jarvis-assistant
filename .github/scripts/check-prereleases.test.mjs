import assert from "node:assert/strict";
import test from "node:test";

import { isPrerelease, refusedPrereleases, unusedExceptions } from "./check-prereleases.mjs";

/** Packages as `cargo metadata` lists them. */
const PACKAGES = [
  { name: "ort", version: "2.0.0-rc.15" },
  { name: "ort-sys", version: "2.0.0-rc.15" },
  { name: "ptts", version: "0.4.0-rc.3" },
  { name: "toml_edit", version: "0.25.21+spec-1.1.0" },
  { name: "serde", version: "1.0.229" },
];

test("build metadata is not a pre-release", () => {
  assert.equal(isPrerelease("0.25.21+spec-1.1.0"), false);
  assert.equal(isPrerelease("1.0.4+wasi-0.2.12"), false);
  assert.equal(isPrerelease("2.0.0-rc.15"), true);
  assert.equal(isPrerelease("1.0.0-alpha+build"), true);
});

test("allows the exceptions of ADR-0040 and ADR-0042 only", () => {
  assert.deepEqual(refusedPrereleases(PACKAGES), []);
});

test("refuses another pre-release", () => {
  const packages = [...PACKAGES, { name: "tokio", version: "2.0.0-beta.1" }];
  assert.deepEqual(refusedPrereleases(packages), ["tokio 2.0.0-beta.1"]);
});

test("the workspace's own beta version is not a dependency pre-release", () => {
  // JAR-254: an app version of `X.Y.Z-beta.N` is our version, not a crate we
  // depend on; `cargo metadata` lists it among the packages.
  const own = { id: "path+file:///repo#jarvis-core@0.1.0-beta.1", name: "jarvis-core", version: "0.1.0-beta.1" };
  const packages = [...PACKAGES, own];
  assert.deepEqual(
    refusedPrereleases(packages, [own.id]),
    [],
    "the workspace's own package is left out",
  );
  assert.deepEqual(
    refusedPrereleases(packages),
    ["jarvis-core 0.1.0-beta.1"],
    "a dependency at that version would still be refused",
  );
});

test("refuses the exception at another release candidate", () => {
  const packages = [{ name: "ort", version: "2.0.0-rc.16" }, ...PACKAGES.slice(1)];
  assert.deepEqual(refusedPrereleases(packages), ["ort 2.0.0-rc.16"]);
});

test("an exception that is locked is used", () => {
  assert.deepEqual(unusedExceptions(PACKAGES), []);
});

test("an exception no longer locked is reported", () => {
  const stable = [
    { name: "ort", version: "2.0.0" },
    { name: "ort-sys", version: "2.0.0" },
    { name: "ptts", version: "0.4.0" },
  ];
  const all = ["ort 2.0.0-rc.15", "ort-sys 2.0.0-rc.15", "ptts 0.4.0-rc.3"];
  assert.deepEqual(unusedExceptions(stable), all);
  assert.deepEqual(unusedExceptions(PACKAGES.slice(3)), all);
});

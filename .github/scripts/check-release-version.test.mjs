import assert from "node:assert/strict";
import test from "node:test";

import { checkRelease, workspaceVersion } from "./check-release-version.mjs";
import { STEPS } from "./local-ci.mjs";

const cargo = (version) => `[workspace]
members = ["crates/*"]

[workspace.package]
version = "${version}"
edition = "2024"

[workspace.dependencies]
version = "9.9.9"
`;

test("the workspace version is the one of [workspace.package]", () => {
  assert.equal(workspaceVersion(cargo("0.1.0")), "0.1.0");
  assert.equal(workspaceVersion('[workspace.package]\nversion = "2.0.13"'), "2.0.13");
});

test("a manifest without a version, or with another pre-release, is refused", () => {
  assert.throws(() => workspaceVersion("[workspace]\nmembers = []\n"), /no version/);
  assert.throws(() => workspaceVersion("[workspace.package]\nedition = \"2024\"\n"), /no version/);
  assert.throws(() => workspaceVersion(cargo("0.2.0-alpha.1")), /X\.Y\.Z or X\.Y\.Z-beta\.N/);
});

test("a beta version is the app's version on the beta channel", () => {
  assert.equal(workspaceVersion(cargo("0.2.0-beta.1")), "0.2.0-beta.1");
});

test("a tag equal to the version is accepted", () => {
  assert.equal(checkRelease({ tag: "v0.1.0", cargoToml: cargo("0.1.0"), tauriConfig: {} }), "0.1.0");
  assert.equal(
    checkRelease({ tag: "v0.1.0-beta.1", cargoToml: cargo("0.1.0-beta.1"), tauriConfig: {} }),
    "0.1.0-beta.1",
  );
});

test("a tag that differs from the version is refused, and says what to do", () => {
  assert.throws(
    () => checkRelease({ tag: "v0.1.1", cargoToml: cargo("0.1.0"), tauriConfig: {} }),
    /does not match the app version 0\.1\.0/,
  );
  assert.throws(
    () =>
      checkRelease({
        tag: "v0.1.1-beta.1",
        cargoToml: cargo("0.1.0-beta.1"),
        tauriConfig: {},
      }),
    /does not match the app version 0\.1\.0-beta\.1/,
  );
});

test("only a vX.Y.Z or vX.Y.Z-beta.N tag is a release", () => {
  for (const tag of ["0.1.0", "v0.1", "v0.1.0-alpha.1", "v0.1.0-beta", "v01.1.0", "release-1", "v"]) {
    assert.throws(
      () => checkRelease({ tag, cargoToml: cargo("0.1.0"), tauriConfig: {} }),
      /expected vX\.Y\.Z/,
      tag,
    );
  }
});

test("tauri.conf.json must not carry a second version", () => {
  assert.throws(
    () => checkRelease({ tag: "v0.1.0", cargoToml: cargo("0.1.0"), tauriConfig: { version: "0.1.0" } }),
    /remove `version`/,
  );
  assert.throws(
    () => checkRelease({ cargoToml: cargo("0.1.0"), tauriConfig: { version: "0.1.0" } }),
    /remove `version`/,
  );
});

test("without a tag only the source is checked", () => {
  assert.equal(checkRelease({ cargoToml: cargo("0.1.0"), tauriConfig: {} }), "0.1.0");
});

test("the local CI runs the app-version check, as the CI's Supply chain job does", () => {
  // JAR-288: the CI refused a second `version` in tauri.conf.json while the
  // pre-push hook did not run this check; a check the CI runs, the local CI
  // runs too (AGENTS.md, « Checks are never bypassed »).
  const step = STEPS.find(({ name }) => name === "app version");
  assert.ok(step, "the app version step is in local-ci.mjs");
  assert.deepEqual(step.cmd, ["node", ".github/scripts/check-release-version.mjs"]);
});

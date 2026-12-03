import assert from "node:assert/strict";
import test from "node:test";

import { checkTauriVersions } from "./check-tauri-versions.mjs";

function fixture() {
  return {
    cargoMetadata: {
      packages: [
        { name: "tauri", version: "2.13.0" },
        { name: "tauri-build", version: "2.8.0" },
      ],
    },
    packageLock: {
      packages: {
        "node_modules/@tauri-apps/api": { version: "2.13.0" },
        "node_modules/@tauri-apps/cli": { version: "2.13.0" },
      },
    },
  };
}

test("accepts matching Tauri versions and ignores tauri-build", () => {
  const checked = checkTauriVersions(fixture());
  assert.deepEqual(checked, ["@tauri-apps/api", "@tauri-apps/cli"]);
});

test("rejects an API minor version mismatch", () => {
  const input = fixture();
  input.packageLock.packages["node_modules/@tauri-apps/api"].version = "2.12.0";
  assert.throws(() => checkTauriVersions(input), /same minor version/);
});

test("rejects a CLI minor version mismatch", () => {
  const input = fixture();
  input.packageLock.packages["node_modules/@tauri-apps/cli"].version = "2.12.0";
  assert.throws(() => checkTauriVersions(input), /same minor version/);
});

test("accepts an exactly matching Tauri plugin", () => {
  const input = fixture();
  input.cargoMetadata.packages.push({ name: "tauri-plugin-fs", version: "2.2.1" });
  input.packageLock.packages["node_modules/@tauri-apps/plugin-fs"] = { version: "2.2.1" };
  assert.deepEqual(checkTauriVersions(input), [
    "@tauri-apps/api",
    "@tauri-apps/cli",
    "@tauri-apps/plugin-fs",
  ]);
});

test("rejects a plugin patch version mismatch", () => {
  const input = fixture();
  input.cargoMetadata.packages.push({ name: "tauri-plugin-fs", version: "2.2.1" });
  input.packageLock.packages["node_modules/@tauri-apps/plugin-fs"] = { version: "2.2.2" };
  assert.throws(() => checkTauriVersions(input), /exact same version/);
});

test("rejects a missing required npm package", () => {
  const input = fixture();
  delete input.packageLock.packages["node_modules/@tauri-apps/api"];
  assert.throws(() => checkTauriVersions(input), /missing from package-lock.json/);
});

test("rejects a missing Cargo plugin package", () => {
  const input = fixture();
  input.packageLock.packages["node_modules/@tauri-apps/plugin-fs"] = { version: "2.2.1" };
  assert.throws(() => checkTauriVersions(input), /expected one Cargo package/);
});

test("rejects a prerelease package version", () => {
  const input = fixture();
  input.packageLock.packages["node_modules/@tauri-apps/api"].version = "2.13.0-rc.1";
  assert.throws(() => checkTauriVersions(input), /expected a stable x.y.z version/);
});

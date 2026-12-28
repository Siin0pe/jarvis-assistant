import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  isPrerelease,
  readNpmState,
  refusedNpmPrereleases,
  refusedPrereleases,
  unusedExceptions,
} from "./check-prereleases.mjs";

/** Packages as `cargo metadata` lists them. */
const PACKAGES = [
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

test("allows the exception of ADR-0042 only", () => {
  assert.deepEqual(refusedPrereleases(PACKAGES), []);
});

test("refuses another pre-release", () => {
  const packages = [...PACKAGES, { name: "tokio", version: "2.0.0-beta.1" }];
  assert.deepEqual(refusedPrereleases(packages), ["tokio 2.0.0-beta.1"]);
});

test("the workspace's own beta version is not a dependency pre-release", () => {
  // An app version of `X.Y.Z-beta.N` is our version, not a crate we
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
  const packages = [{ name: "ptts", version: "0.4.0-rc.4" }, ...PACKAGES.slice(1)];
  assert.deepEqual(refusedPrereleases(packages), ["ptts 0.4.0-rc.4"]);
});

test("an exception that is locked is used", () => {
  assert.deepEqual(unusedExceptions(PACKAGES), []);
});

test("an exception no longer locked is reported", () => {
  const stable = [{ name: "ptts", version: "0.4.0" }];
  const all = ["ptts 0.4.0-rc.3"];
  assert.deepEqual(unusedExceptions(stable), all);
  assert.deepEqual(unusedExceptions(PACKAGES.slice(1)), all);
});

test("direct npm dependencies that are stable pass, ignoring transitive pre-releases", () => {
  const manifests = [
    { dir: "", manifest: { devDependencies: { eslint: "^10.0.0" } } },
    { dir: "crates/jarvis-shell", manifest: { dependencies: { svelte: "^5.0.0" } } },
  ];
  const lock = {
    packages: {
      "node_modules/eslint": { version: "10.17.0" },
      "node_modules/svelte": { version: "5.60.2" },
      "node_modules/transitive-dep": { version: "1.0.0-alpha.1" },
    },
  };
  assert.deepEqual(refusedNpmPrereleases(manifests, lock), []);
});

test("a direct npm pre-release fails in any dependency section", () => {
  for (const section of ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"]) {
    const manifests = [{ dir: "crates/jarvis-shell", manifest: { [section]: { vite: "^8.0.0-beta.1" } } }];
    const lock = {
      packages: {
        "node_modules/vite": { version: "8.0.0-beta.1" },
      },
    };
    assert.deepEqual(refusedNpmPrereleases(manifests, lock), ["vite 8.0.0-beta.1"], section);
  }
});

test("workspace node_modules takes precedence over root node_modules", () => {
  const manifests = [{ dir: "crates/jarvis-shell", manifest: { dependencies: { svelte: "^5.0.0" } } }];

  const localPrerelease = {
    packages: {
      "node_modules/svelte": { version: "5.60.2" },
      "crates/jarvis-shell/node_modules/svelte": { version: "5.61.0-next.1" },
    },
  };
  assert.deepEqual(refusedNpmPrereleases(manifests, localPrerelease), ["svelte 5.61.0-next.1"]);

  const localStable = {
    packages: {
      "node_modules/svelte": { version: "5.61.0-next.1" },
      "crates/jarvis-shell/node_modules/svelte": { version: "5.60.2" },
    },
  };
  assert.deepEqual(refusedNpmPrereleases(manifests, localStable), []);
});

test("a direct npm dependency missing from package-lock.json fails closed", () => {
  const manifests = [{ dir: "crates/jarvis-shell", manifest: { dependencies: { ghost: "^1.0.0" } } }];
  assert.throws(
    () => refusedNpmPrereleases(manifests, { packages: {} }),
    /ghost \(crates\/jarvis-shell\/package\.json\)/,
  );
  assert.throws(
    () => refusedNpmPrereleases(manifests, { packages: { "node_modules/ghost": {} } }),
    /ghost \(crates\/jarvis-shell\/package\.json\)/,
  );
  assert.throws(() => refusedNpmPrereleases(manifests, {}), /expected a packages object/);
  assert.throws(() => refusedNpmPrereleases(manifests, { packages: [] }), /expected a packages object/);
});

test("readNpmState normalizes relative workspace paths and fails closed on unsupported workspaces", () => {
  const root = mkdtempSync(join(tmpdir(), "jarvis-prereleases-"));
  try {
    mkdirSync(join(root, "crates", "jarvis-shell"), { recursive: true });
    writeFileSync(
      join(root, "package.json"),
      JSON.stringify({ workspaces: ["./crates/jarvis-shell"] }),
    );
    writeFileSync(
      join(root, "crates", "jarvis-shell", "package.json"),
      JSON.stringify({ dependencies: { svelte: "^5.0.0" } }),
    );
    writeFileSync(
      join(root, "package-lock.json"),
      JSON.stringify({
        packages: {
          "node_modules/svelte": { version: "5.60.2" },
          "crates/jarvis-shell/node_modules/svelte": { version: "5.61.0-next.1" },
        },
      }),
    );

    const { manifests, packageLock } = readNpmState(root);
    assert.deepEqual(refusedNpmPrereleases(manifests, packageLock), ["svelte 5.61.0-next.1"]);

    writeFileSync(
      join(root, "package.json"),
      JSON.stringify({ workspaces: { packages: ["crates/jarvis-shell"] } }),
    );
    assert.throws(() => readNpmState(root), /unsupported workspaces field/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the repository's locked direct npm dependencies hold no pre-release", () => {
  const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
  const { manifests, packageLock } = readNpmState(repoRoot);
  assert.deepEqual(refusedNpmPrereleases(manifests, packageLock), []);
});

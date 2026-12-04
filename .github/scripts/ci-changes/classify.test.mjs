import assert from "node:assert/strict";
import test from "node:test";

import {
  classifyPath,
  classifyPaths,
  requestAllJobs,
  unknownPaths,
} from "./classify.mjs";

// Expected flags, written in full so that a test never recomputes them.
const NONE = { all: false, rust: false, frontend: false, msrv: false, supplyChain: false, tauriBuild: false, rustLinux: false, rustMacos: false, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };
const EVERY = { all: true, rust: true, frontend: true, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const RUST_MS_TAURI = { all: false, rust: true, frontend: false, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const RUST_FRONTEND_MS_TAURI = { all: false, rust: true, frontend: true, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const CARGO = { all: false, rust: true, frontend: false, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const NODE = { all: false, rust: false, frontend: true, msrv: false, supplyChain: true, tauriBuild: true, rustLinux: false, rustMacos: false, tauriBuildLinux: true, tauriBuildMacos: true, coverage: false };
const SUPPLY_CHAIN = { all: false, rust: false, frontend: false, msrv: false, supplyChain: true, tauriBuild: false, rustLinux: false, rustMacos: false, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };
const CLIPPY = { all: false, rust: true, frontend: false, msrv: false, supplyChain: false, tauriBuild: false, rustLinux: true, rustMacos: true, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };
const NEXTEST = { all: false, rust: true, frontend: false, msrv: false, supplyChain: false, tauriBuild: false, rustLinux: true, rustMacos: true, tauriBuildLinux: false, tauriBuildMacos: false, coverage: true };

test("requests no job for a documentation-only change", () => {
  const docsPaths = [
    "README.md", "AGENTS.md", "CLAUDE.md", "LICENSE", ".github/pull_request_template.md",
    "docs/architecture.md", "docs/decisions/ADR-0012-local-storage.md",
  ];
  for (const path of docsPaths) {
    assert.deepEqual(classifyPaths([path]), NONE, path);
  }
  assert.deepEqual(classifyPaths(docsPaths), NONE);
});

test("requests Rust, Frontend, MSRV and Tauri build for the protocol crate", () => {
  const paths = ["crates/jarvis-protocol/src/turn.rs", "crates/jarvis-protocol/build.rs", "crates/jarvis-protocol/tests/contract.rs"];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), RUST_FRONTEND_MS_TAURI, path);
  }
});

test("requests Rust, Frontend, MSRV and Tauri build for the shell crate", () => {
  const paths = [
    "crates/jarvis-shell/src/lib.rs", "crates/jarvis-shell/src/lib/protocol/Turn.ts",
    "crates/jarvis-shell/src/routes/+page.svelte", "crates/jarvis-shell/src-tauri/tauri.conf.json",
    "crates/jarvis-shell/vite.config.ts",
  ];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), RUST_FRONTEND_MS_TAURI, path);
  }
});

test("requests Rust, MSRV and Tauri build for another crate", () => {
  const paths = ["crates/jarvis-core/src/lib.rs", "crates/jarvis-cli/src/main.rs", "crates/jarvis-storage/src/lib.rs", "crates/jarvis-voice/src/lib.rs"];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), RUST_MS_TAURI, path);
  }
});

test("requests Rust, MSRV, Supply chain and Tauri build for Cargo manifests and lockfiles", () => {
  const paths = ["Cargo.toml", "Cargo.lock", "crates/jarvis-core/Cargo.toml", "crates/jarvis-storage/Cargo.toml"];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), CARGO, path);
  }
});

test("requests every job for a Cargo manifest of the shell crate", () => {
  // The manifest rule and the shell rule add up.
  const paths = ["crates/jarvis-shell/src-tauri/Cargo.toml", "crates/jarvis-shell/src-tauri/Cargo.lock"];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), EVERY, path);
  }
});

test("requests Frontend, Supply chain and Tauri build for npm manifests and the Node version", () => {
  for (const path of ["package.json", "package-lock.json", ".node-version"]) {
    assert.deepEqual(classifyPaths([path]), NODE, path);
  }
});

test("requests Supply chain only for deny.toml", () => {
  assert.deepEqual(classifyPaths(["deny.toml"]), SUPPLY_CHAIN);
});

test("requests no job for the Renovate configuration, and only at its documented path", () => {
  assert.deepEqual(classifyPaths([".github/renovate.json"]), NONE);
  assert.deepEqual(classifyPath(".github/renovate.json"), { jobs: [], unknown: false });
  // Another Renovate file is not the configuration this repository uses: unknown.
  for (const path of ["renovate.json", ".github/renovate.json5", ".renovaterc.json"]) {
    assert.deepEqual(classifyPath(path), { jobs: [], unknown: true }, path);
  }
});

test("requests Rust, MSRV and Tauri build for the pinned toolchain", () => {
  assert.deepEqual(classifyPaths(["rust-toolchain.toml"]), RUST_MS_TAURI);
});

test("requests Rust only for clippy.toml", () => {
  assert.deepEqual(classifyPaths(["clippy.toml"]), CLIPPY);
});

test("requests the Rust and coverage jobs for the nextest configuration", () => {
  assert.deepEqual(classifyPaths([".config/nextest.toml"]), NEXTEST);
  // Another file of the folder is not covered by the rule.
  assert.equal(classifyPath(".config/other.toml").unknown, true);
});

test("requests the cargo jobs for the cargo configuration", () => {
  assert.deepEqual(classifyPaths([".cargo/config.toml"]), CARGO);
});

test("requests no job for the cargo-mutants configuration", () => {
  // Only the scheduled Mutants workflow reads it, not a job of this workflow.
  assert.deepEqual(classifyPaths([".cargo/mutants.toml"]), NONE);
  assert.equal(classifyPath(".cargo/mutants.toml").unknown, false);
  // A neighbour is still Cargo configuration.
  assert.deepEqual(classifyPaths([".cargo/mutants.toml", ".cargo/config.toml"]), CARGO);
});

test("requests every job for the workflow, its actions, its scripts and the plugins", () => {
  const paths = [
    ".github/workflows/ci.yml", ".github/workflows/mutants.yml", ".github/workflows/release.yml", ".github/actions/detect/action.yml",
    ".github/scripts/ci-changes.mjs",
    ".github/scripts/check-tauri-versions.mjs", "plugins/README.md", "plugins/reminders/Cargo.toml",
  ];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), EVERY, path);
    // Known, not unknown: an unknown path also requests every job, with a warning.
    assert.equal(classifyPath(path).unknown, false, path);
  }
});

test("requests every job for an unknown path", () => {
  const paths = ["rustfmt.toml", ".gitignore", ".editorconfig", "tools/build.ps1", "src/main.rs"];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), EVERY, path);
    assert.deepEqual(classifyPath(path), { jobs: [], unknown: true }, path);
  }
  assert.deepEqual(unknownPaths(paths), paths);
});

test("requests every job for a path that is not a plain relative path", () => {
  const paths = [
    "/etc/passwd", "../secrets.txt", "docs/../../crates/jarvis-core/src/lib.rs",
    "docs\\..\\crates\\jarvis-core\\src\\lib.rs", "docs//architecture.md", "docs/", "", 42, null,
  ];
  for (const path of paths) {
    assert.deepEqual(classifyPaths([path]), EVERY, JSON.stringify(path));
  }
});

test("requests every job for an empty or invalid list of paths", () => {
  assert.deepEqual(classifyPaths([]), EVERY);
  assert.deepEqual(classifyPaths(undefined), EVERY);
  assert.deepEqual(classifyPaths("docs/architecture.md"), EVERY);
  assert.deepEqual(classifyPaths(null), EVERY);
});

test("accumulates the jobs of every path and lets an unknown path win", () => {
  assert.deepEqual(classifyPaths(["docs/architecture.md", "crates/jarvis-core/src/lib.rs"]), RUST_MS_TAURI);
  assert.deepEqual(classifyPaths(["deny.toml", "crates/jarvis-core/src/lib.rs"]), CARGO);
  assert.deepEqual(classifyPaths(["docs/architecture.md", "rustfmt.toml"]), EVERY);
  assert.deepEqual(unknownPaths(["docs/architecture.md", "rustfmt.toml"]), ["rustfmt.toml"]);
});

test("requestAllJobs returns the fail-open flags", () => {
  assert.deepEqual(requestAllJobs(), EVERY);
});

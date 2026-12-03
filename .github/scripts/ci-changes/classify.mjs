// Path classification for the CI change detector (JAR-40, increment B).
//
// The classification is deliberately conservative: a path that no rule covers
// requests every job, and the rules add up when several of them match a path.

/** Jobs of the CI workflow, in the order the workflow declares them. */
export const JOB_KEYS = [
  "rust",
  "frontend",
  "msrv",
  "supplyChain",
  "tauriBuild",
  // Linux and macOS jobs are non-blocking until the port is stable (ADR-0014).
  "rustLinux",
  "rustMacos",
  "tauriBuildLinux",
  "tauriBuildMacos",
];

// A Rust source change compiles in the Rust job, in the MSRV job and in the
// Tauri build; cargo-deny only sees it through its manifests.
const RUST_JOBS = ["rust", "msrv", "tauriBuild"];
// The Linux and macOS Rust and Tauri jobs compile the same inputs as their
// Windows counterparts, so every Rust rule covers them too.
const UNIX_RUST_JOBS = ["rustLinux", "rustMacos"];
const UNIX_TAURI_JOBS = ["tauriBuildLinux", "tauriBuildMacos"];
// The protocol crate and the shell crate hold the types shared with the HUD
// and the generated TypeScript bindings, so the frontend is affected too.
const RUST_AND_FRONTEND_JOBS = ["rust", "frontend", "msrv", "tauriBuild"];
const CARGO_MANIFEST_JOBS = ["rust", "msrv", "supplyChain", "tauriBuild"];
const NODE_MANIFEST_JOBS = ["frontend", "supplyChain", "tauriBuild"];

// Every job that compiles or bundles Rust, on every system.
const RUST_BUILD_JOBS = [
  ...new Set([...RUST_JOBS, ...UNIX_RUST_JOBS, ...UNIX_TAURI_JOBS]),
];
const CARGO_BUILD_JOBS = [
  ...new Set([...CARGO_MANIFEST_JOBS, ...UNIX_RUST_JOBS, ...UNIX_TAURI_JOBS]),
];
const NODE_BUILD_JOBS = [...new Set([...NODE_MANIFEST_JOBS, ...UNIX_TAURI_JOBS])];

/** Paths that cannot change a build, a test or a dependency. */
const DOCS_ONLY_PATHS = new Set([
  "README.md",
  "AGENTS.md",
  "CLAUDE.md",
  "LICENSE",
  ".github/pull_request_template.md",
]);
const DOCS_ONLY_PREFIXES = ["docs/"];

function toFlags(requested) {
  const flags = { all: JOB_KEYS.every((job) => requested.has(job)) };
  for (const job of JOB_KEYS) {
    flags[job] = requested.has(job);
  }
  return flags;
}

/**
 * Builds the flags that request the five jobs, the answer to every failure.
 *
 * @returns {{ all: boolean, rust: boolean, frontend: boolean, msrv: boolean, supplyChain: boolean, tauriBuild: boolean }}
 */
export function requestAllJobs() {
  return toFlags(new Set(JOB_KEYS));
}

/**
 * Tells whether a path is a plain repository-relative path.
 *
 * Anything else (an absolute path, a backslash, a `.` or `..` segment, an empty
 * segment) is reported as unknown instead of being normalised, so that a
 * traversal cannot turn an unknown path into a documentation-only one.
 *
 * @param {unknown} path Path to check.
 * @returns {boolean}
 */
function isSafeRelativePath(path) {
  if (typeof path !== "string" || path.length === 0) {
    return false;
  }
  if (path.includes("\\") || path.startsWith("/")) {
    return false;
  }
  return path.split("/").every((segment) => segment.length > 0 && segment !== "." && segment !== "..");
}

/**
 * Classifies one repository-relative path.
 *
 * @param {unknown} path Path as reported by `git diff --name-only`.
 * @returns {{ jobs: string[], unknown: boolean }} The jobs the path needs, and
 * whether the path is unknown and must request every job.
 */
export function classifyPath(path) {
  if (!isSafeRelativePath(path)) {
    return { jobs: [], unknown: true };
  }

  // The workflow and its scripts decide which checks run, and a plugin can be
  // written in any language: both request every job.
  if (path.startsWith(".github/workflows/") || path.startsWith(".github/scripts/")) {
    return { jobs: [...JOB_KEYS], unknown: false };
  }
  if (path.startsWith("plugins/")) {
    return { jobs: [...JOB_KEYS], unknown: false };
  }

  const requested = new Set();
  const add = (jobs) => {
    for (const job of jobs) {
      requested.add(job);
    }
  };

  const name = path.slice(path.lastIndexOf("/") + 1);
  if (name === "Cargo.toml" || name === "Cargo.lock") {
    add(CARGO_BUILD_JOBS);
  }
  if (name === "package.json" || name === "package-lock.json" || name === ".node-version") {
    add(NODE_BUILD_JOBS);
  }
  if (name === "deny.toml") {
    add(["supplyChain"]);
  }
  if (name === "rust-toolchain.toml") {
    add(RUST_BUILD_JOBS);
  }
  if (name === "clippy.toml") {
    add(["rust", ...UNIX_RUST_JOBS]);
  }
  if (path.startsWith(".cargo/")) {
    add(CARGO_BUILD_JOBS);
  }
  if (path.startsWith("crates/jarvis-protocol/") || path.startsWith("crates/jarvis-shell/")) {
    add([...RUST_AND_FRONTEND_JOBS, ...UNIX_RUST_JOBS, ...UNIX_TAURI_JOBS]);
  } else if (path.startsWith("crates/")) {
    add(RUST_BUILD_JOBS);
  }

  if (requested.size > 0) {
    return { jobs: JOB_KEYS.filter((job) => requested.has(job)), unknown: false };
  }
  if (DOCS_ONLY_PATHS.has(path) || DOCS_ONLY_PREFIXES.some((prefix) => path.startsWith(prefix))) {
    return { jobs: [], unknown: false };
  }
  return { jobs: [], unknown: true };
}

/**
 * Lists the paths that no rule covers.
 *
 * @param {unknown} paths Paths to classify.
 * @returns {string[]} The unknown paths, empty when the input is not a list.
 */
export function unknownPaths(paths) {
  if (!Array.isArray(paths)) {
    return [];
  }
  return paths.filter((path) => classifyPath(path).unknown);
}

/**
 * Classifies the paths a change touches.
 *
 * An empty list is unexpected (a pull request changes something, so an empty
 * diff means the detection is wrong) and requests every job, like an unknown
 * path and a value that is not a list of paths.
 *
 * @param {unknown} paths Paths as reported by `git diff --name-only`.
 * @returns {{ all: boolean, rust: boolean, frontend: boolean, msrv: boolean, supplyChain: boolean, tauriBuild: boolean }}
 */
export function classifyPaths(paths) {
  if (!Array.isArray(paths) || paths.length === 0) {
    return requestAllJobs();
  }

  const requested = new Set();
  for (const path of paths) {
    const classification = classifyPath(path);
    if (classification.unknown) {
      return requestAllJobs();
    }
    for (const job of classification.jobs) {
      requested.add(job);
    }
  }
  return toFlags(requested);
}

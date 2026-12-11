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
  // Linux jobs, required checks like the Windows ones (ADR-0014, JAR-50);
  // macOS is no longer built nor tested (ADR-0069, JAR-256).
  "rustLinux",
  "tauriBuildLinux",
  // Code coverage is informative and never blocks a merge (JAR-57).
  "coverage",
];

// The Linux jobs check the same inputs as their Windows
// counterparts: a rule requests the Windows job, and its mirrors follow.
const MIRRORS = {
  rust: ["rustLinux"],
  tauriBuild: ["tauriBuildLinux"],
};

// A Rust source change compiles in the Rust job, in the MSRV job and in the
// Tauri build, and changes the coverage of the tests; cargo-deny only sees it
// through its manifests. Clippy's settings do not change the coverage.
const RUST_JOBS = ["rust", "msrv", "tauriBuild", "coverage"];
// The protocol crate and the shell crate hold the types shared with the HUD
// and the generated TypeScript bindings, so the frontend is affected too.
const RUST_AND_FRONTEND_JOBS = ["rust", "frontend", "msrv", "tauriBuild", "coverage"];
const CARGO_MANIFEST_JOBS = ["rust", "msrv", "supplyChain", "tauriBuild", "coverage"];
const NODE_MANIFEST_JOBS = ["frontend", "supplyChain", "tauriBuild"];

// The workflow, its local actions and its scripts decide which checks run,
// and a plugin can be written in any language: all request every job.
const EVERY_JOB_PREFIXES = [".github/workflows/", ".github/actions/", ".github/scripts/", "plugins/"];

/**
 * Paths that cannot change a build, a test or a dependency. The Renovate
 * configuration (ADR-0019) only tells the Renovate app which pull requests to
 * open; those pull requests change manifests and lockfiles, which request
 * their own jobs.
 */
const DOCS_ONLY_PATHS = new Set([
  "README.md",
  "LICENSE",
  ".github/pull_request_template.md",
  ".github/renovate.json",
]);
const DOCS_ONLY_PREFIXES = ["docs/"];

/**
 * The files agents read (every `AGENTS.md` and `CLAUDE.md`, and `docs/rules/`)
 * cannot change a build, but `check-agent-docs.mjs` reads them (ADR-0075), and
 * the Supply chain job runs it: they request that job and no other, wherever
 * the file is (a crate's `AGENTS.md` does not run the Rust jobs).
 */
function isAgentFile(path) {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return name === "AGENTS.md" || name === "CLAUDE.md" || path.startsWith("docs/rules/");
}

function toFlags(requested) {
  const flags = { all: JOB_KEYS.every((job) => requested.has(job)) };
  for (const job of JOB_KEYS) {
    flags[job] = requested.has(job);
  }
  return flags;
}

/**
 * Builds the flags that request every job, the answer to every failure.
 *
 * @returns {Record<string, boolean>} `all` plus one flag per key of {@link JOB_KEYS}.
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

  if (isAgentFile(path)) {
    return { jobs: ["supplyChain"], unknown: false };
  }

  if (EVERY_JOB_PREFIXES.some((prefix) => path.startsWith(prefix))) {
    return { jobs: [...JOB_KEYS], unknown: false };
  }

  const requested = new Set();
  const add = (jobs) => {
    for (const job of jobs) {
      requested.add(job);
      for (const mirror of MIRRORS[job] ?? []) {
        requested.add(mirror);
      }
    }
  };

  const name = path.slice(path.lastIndexOf("/") + 1);
  if (name === "Cargo.toml" || name === "Cargo.lock") {
    add(CARGO_MANIFEST_JOBS);
  }
  if (name === "package.json" || name === "package-lock.json" || name === ".node-version") {
    add(NODE_MANIFEST_JOBS);
  }
  if (name === "deny.toml") {
    add(["supplyChain"]);
  }
  if (name === "rust-toolchain.toml") {
    add(RUST_JOBS);
  }
  if (name === "clippy.toml") {
    add(["rust"]);
  }
  // The nextest configuration only changes how the tests run: the Rust jobs
  // and the coverage job.
  if (path === ".config/nextest.toml") {
    add(["rust", "coverage"]);
  }
  if (path.startsWith(".cargo/")) {
    add(CARGO_MANIFEST_JOBS);
  }
  if (path.startsWith("crates/jarvis-protocol/") || path.startsWith("crates/jarvis-shell/")) {
    add(RUST_AND_FRONTEND_JOBS);
  } else if (path.startsWith("crates/")) {
    add(RUST_JOBS);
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
 * @returns {Record<string, boolean>} `all` plus one flag per key of {@link JOB_KEYS}.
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

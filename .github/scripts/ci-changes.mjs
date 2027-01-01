// Change detector for the CI workflow.
//
// Two modes:
//   * `--pull-request [--expect-head <sha>]`: decide whether a pull request
//     needs the code jobs (`code=true`) or touches only documentation and agent
//     files (`code=false`), read from the merge commit that `actions/checkout`
//     leaves at HEAD;
//   * `--all`: output `code=true` without touching Git — the workflow uses it
//     on push to `main` and on `workflow_dispatch`.
//
// Why the detector does not diff `HEAD^1...HEAD^2`: `actions/checkout` with
// `fetch-depth: 2` fetches the merge commit and its two parents, not the fork
// point, so Git cannot compute a merge base. Diffing the merge commit against
// its first parent needs only those two commits and reports the paths the pull
// request adds to the base branch.
//
// Fail-open: any Git error, missing or invalid argument, stale checkout,
// unexpectedly empty diff, unsafe path or non-documentation path outputs
// `code=true` and exits 0 (a required check whose setup step failed would
// otherwise be skipped). Only an unwritable `GITHUB_OUTPUT` fails loudly.

import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** A commit SHA, abbreviated or full. Refs and options are refused. */
export const SHA_PATTERN = /^[0-9a-f]{7,64}$/i;

const OPTIONS = new Map([["--expect-head", "expectHead"]]);

const GIT_DIFF_ARGUMENTS = [
  "diff",
  "--name-only",
  // Report the deleted path of a rename too, so moving code into `docs/` is
  // never classified as documentation-only.
  "--no-renames",
  "--no-ext-diff",
  "--no-color",
  // NUL separators keep paths containing spaces, quotes or newlines intact.
  "-z",
];

/**
 * Exact repository-relative paths that cannot change a build, test or
 * dependency. Agent files (`AGENTS.md`, `CLAUDE.md`, `docs/rules/`) are
 * checked unconditionally by `Supply chain` (`check-agent-docs.mjs`, ADR-0250),
 * and the decision records by `check-adr.mjs`.
 */
const DOCS_ONLY_PATHS = new Set([
  "README.md",
  "LICENSE",
  ".github/pull_request_template.md",
  ".github/renovate.json",
]);

function isSha(value) {
  return typeof value === "string" && SHA_PATTERN.test(value);
}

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
 * Tells whether `path` is a documentation or agent-rules file.
 *
 * Anything else (code, manifests, workflows, unknown or unsafe paths) returns
 * `false` so the caller runs the code jobs.
 *
 * @param {unknown} path Repository-relative path from `git diff --name-only`.
 * @returns {boolean}
 */
export function isDocPath(path) {
  if (!isSafeRelativePath(path)) {
    return false;
  }
  if (DOCS_ONLY_PATHS.has(path) || path.startsWith("docs/")) {
    return true;
  }
  const name = path.slice(path.lastIndexOf("/") + 1);
  return name === "AGENTS.md" || name === "CLAUDE.md";
}

/**
 * Tells whether `paths` requires the code jobs.
 *
 * Returns `true` on an empty or invalid list, or when any path is outside the
 * documentation allowlist.
 *
 * @param {unknown} paths Changed repository-relative paths.
 * @returns {boolean}
 */
export function needsCode(paths) {
  if (!Array.isArray(paths) || paths.length === 0) {
    return true;
  }
  return paths.some((path) => !isDocPath(path));
}

/**
 * Runs Git and returns its standard output.
 *
 * @param {string[]} args Arguments passed to Git.
 * @param {{ cwd: string }} options Working directory of the command.
 * @returns {string}
 */
export function execGit(args, { cwd }) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  });
}

/**
 * Reads the merge commit checked out at HEAD and its two parents.
 *
 * @param {{ cwd?: string, runGit?: Function }} options
 * @returns {{ commit: string, base: string, head: string }}
 */
export function mergeCommit({ cwd = process.cwd(), runGit = execGit } = {}) {
  const output = runGit(["rev-list", "--parents", "-n", "1", "HEAD"], { cwd });
  if (typeof output !== "string") {
    throw new Error("git rev-list returned something else than text");
  }

  const revisions = output.trim().split(/\s+/).filter((revision) => revision.length > 0);
  const [commit, ...parents] = revisions;
  if (commit === undefined || parents.length !== 2) {
    throw new Error(`HEAD is not a merge commit with two parents (${parents.length} parent(s))`);
  }
  for (const revision of revisions) {
    if (!isSha(revision)) {
      throw new Error(`git rev-list returned an unexpected revision: ${JSON.stringify(revision)}`);
    }
  }
  return { commit, base: parents[0], head: parents[1] };
}

/**
 * Lists the paths a pull request adds to its base branch.
 *
 * @param {{ cwd?: string, runGit?: Function, expectHead?: string | null }} options
 * @returns {string[]}
 */
export function pullRequestPaths({ cwd = process.cwd(), runGit = execGit, expectHead = null } = {}) {
  const { commit, base, head } = mergeCommit({ cwd, runGit });
  if (expectHead !== null) {
    if (!isSha(expectHead)) {
      throw new Error("the expected head SHA is missing or is not a commit SHA");
    }
    if (head !== expectHead.toLowerCase()) {
      throw new Error(`the merge commit was built from ${head}, not from the expected head ${expectHead}`);
    }
  }
  const output = runGit([...GIT_DIFF_ARGUMENTS, base, commit], { cwd });
  if (typeof output !== "string") {
    throw new Error("git diff returned something else than text");
  }
  return output.split("\0").filter((path) => path.length > 0);
}

/**
 * Decides whether the pull request checked out at HEAD needs the code jobs.
 *
 * Every failure fails open (`code: true`) with an explanatory warning.
 *
 * @param {{ expectHead?: string | null, cwd?: string, runGit?: Function }} options
 * @returns {{ code: boolean, warnings: string[] }}
 */
export function detectPullRequest({ expectHead = null, cwd = process.cwd(), runGit = execGit } = {}) {
  try {
    const paths = pullRequestPaths({ cwd, runGit, expectHead });
    const warnings = paths.length === 0 ? ["git diff reported no changed path"] : [];
    return { code: needsCode(paths), warnings };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return { code: true, warnings: [`pull request detection failed: ${message}`] };
  }
}

/**
 * Parses the command line.
 *
 * @param {unknown} argv Arguments that follow the script name.
 * @returns {{ mode: "all" | "pullRequest" | null, expectHead: string | null, errors: string[] }}
 */
export function parseArgs(argv) {
  const values = { mode: null, expectHead: null };
  if (!Array.isArray(argv)) {
    return { ...values, errors: ["no argument was given"] };
  }

  const errors = [];
  const modes = new Set();
  const seen = new Set();
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    if (typeof argument !== "string") {
      errors.push("an argument is not a string");
      continue;
    }

    const separator = argument.startsWith("--") ? argument.indexOf("=") : -1;
    const name = separator === -1 ? argument : argument.slice(0, separator);
    if (name === "--all" || name === "--pull-request") {
      if (separator !== -1) {
        errors.push(`${name} does not take a value`);
        continue;
      }
      modes.add(name);
      continue;
    }

    const option = OPTIONS.get(name);
    if (option === undefined) {
      errors.push(`unknown argument ${JSON.stringify(argument)}`);
      continue;
    }
    seen.add(option);

    let value;
    if (separator === -1) {
      value = argv[index + 1];
      index += 1;
    } else {
      value = argument.slice(separator + 1);
    }

    if (typeof value !== "string" || value.length === 0) {
      errors.push(`${name} needs a commit SHA`);
      continue;
    }
    if (!SHA_PATTERN.test(value)) {
      errors.push(`${name} is not a commit SHA: ${JSON.stringify(value)}`);
      continue;
    }
    if (values[option] !== null) {
      errors.push(`${name} was given more than once`);
      continue;
    }
    values[option] = value;
  }

  if (modes.size > 1) {
    errors.push("--all and --pull-request cannot be combined");
  }
  if (modes.has("--all") && seen.has("expectHead")) {
    errors.push("--all does not take --expect-head");
  }
  if (modes.size === 0) {
    errors.push("--all or --pull-request is missing");
  } else {
    values.mode = modes.has("--all") ? "all" : "pullRequest";
  }

  return { ...values, errors };
}

/**
 * Renders the single `code` flag as a GitHub Actions output line.
 *
 * @param {boolean} code Whether the code jobs must run.
 * @returns {string}
 */
export function formatOutputs(code) {
  return `code=${code === true}\n`;
}

/**
 * Writes the output to `GITHUB_OUTPUT` when set, and to standard output
 * otherwise.
 *
 * @param {boolean} code Whether the code jobs must run.
 * @param {{ env?: object, stdout?: { write: Function } }} options
 */
export function writeOutputs(code, { env = process.env, stdout = process.stdout } = {}) {
  const text = formatOutputs(code);
  const target = env.GITHUB_OUTPUT;
  if (typeof target === "string" && target.length > 0) {
    appendFileSync(target, text, "utf8");
    return;
  }
  stdout.write(text);
}

/**
 * Runs the command line.
 *
 * @param {string[]} argv Arguments that follow the script name.
 * @param {{ env?: object, cwd?: string, stdout?: object, stderr?: object, runGit?: Function }} io
 * @returns {number} 0 when the output was written, 1 when it could not be written.
 */
export function main(argv = process.argv.slice(2), io = {}) {
  const {
    env = process.env,
    cwd = process.cwd(),
    stdout = process.stdout,
    stderr = process.stderr,
    runGit = execGit,
  } = io;

  const parsed = parseArgs(argv);
  let code;
  let warnings;
  if (parsed.errors.length > 0) {
    code = true;
    warnings = parsed.errors.map((error) => `argument problem: ${error}`);
  } else if (parsed.mode === "all") {
    code = true;
    warnings = [];
  } else {
    ({ code, warnings } = detectPullRequest({ expectHead: parsed.expectHead, cwd, runGit }));
  }

  for (const warning of warnings) {
    stderr.write(`ci-changes: warning: ${warning}\n`);
  }

  try {
    writeOutputs(code, { env, stdout });
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    stderr.write(`ci-changes: error: cannot write the outputs: ${message}\n`);
    stdout.write(formatOutputs(code));
    return 1;
  }

  stderr.write(`ci-changes: code=${code}\n`);
  return 0;
}

function runCli() {
  try {
    return main();
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`ci-changes: error: ${message}`);
    // An unexpected failure must not skip a check: request the code jobs.
    try {
      writeOutputs(true);
      return 0;
    } catch {
      console.error("ci-changes: error: cannot write the outputs");
      return 1;
    }
  }
}

const isDirectRun =
  process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isDirectRun) {
  process.exitCode = runCli();
}

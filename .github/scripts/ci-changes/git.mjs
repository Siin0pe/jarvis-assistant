// Git access for the CI change detector (JAR-40, increment B).
//
// Two ways to list the paths of a change:
//   * a range, `git diff <base>...<head>`, kept for the tests and for a clone
//     that holds the whole history;
//   * a pull request, read from the merge commit that `actions/checkout` leaves
//     at HEAD.
//
// Why the pull request mode does not diff `HEAD^1...HEAD^2`: `actions/checkout`
// with `fetch-depth: 2` fetches the merge commit and its two parents, but not
// the commit the branch forked from, so Git cannot compute the merge base and
// answers `fatal: no merge base` (measured on PR #9 and on a synthetic
// repository). Diffing the merge commit against its first parent needs only
// those two commits, and reports the paths the pull request adds to the base
// branch. Diffing the two parents (`HEAD^1 HEAD^2`) would also report the paths
// the base branch changed since the fork point.
//
// No value from outside this module reaches Git as an option: a range takes
// hexadecimal SHAs only, and a pull request takes revisions that Git itself
// returned.

import { execFileSync } from "node:child_process";

import { classifyPaths, requestAllJobs, unknownPaths } from "./classify.mjs";

/** A commit SHA, abbreviated or full. Refs and options are refused. */
export const SHA_PATTERN = /^[0-9a-f]{7,64}$/i;

const GIT_DIFF_ARGUMENTS = [
  "diff",
  "--name-only",
  // A rename must report the deleted path too, so that moving a file out of an
  // unknown location is never read as a documentation-only change.
  "--no-renames",
  "--no-ext-diff",
  "--no-color",
  // NUL separators keep paths containing spaces, quotes or newlines intact.
  "-z",
];

/**
 * Runs Git and returns its standard output.
 *
 * @param {string[]} args Arguments passed to Git.
 * @param {{ cwd: string }} options Working directory of the command.
 * @returns {string} The standard output of Git.
 * @throws {Error} When Git fails or is not found.
 */
export function execGit(args, { cwd }) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  });
}

function message(error) {
  return error instanceof Error ? error.message : String(error);
}

function isSha(value) {
  return typeof value === "string" && SHA_PATTERN.test(value);
}

function diffPaths(runGit, revisions, cwd) {
  const output = runGit([...GIT_DIFF_ARGUMENTS, ...revisions], { cwd });
  if (typeof output !== "string") {
    throw new Error("git diff returned something else than text");
  }
  return output.split("\0").filter((path) => path.length > 0);
}

function summarize(paths) {
  const warnings = [];
  const unknown = unknownPaths(paths);
  if (paths.length === 0) {
    warnings.push("git diff reported no changed path");
  }
  if (unknown.length > 0) {
    // Quoted, so that a path holding a newline cannot forge a log line.
    warnings.push(`unknown path(s): ${unknown.map((path) => JSON.stringify(path)).join(", ")}`);
  }
  return { flags: classifyPaths(paths), warnings };
}

/**
 * Lists the paths changed between the merge base of two commits and the head.
 *
 * The three-dot range is the diff a pull request introduces, whatever the base
 * branch did since the branch was created. It needs the commit the branch
 * forked from, so it only works in a clone that holds it.
 *
 * @param {{ base: string, head: string, cwd?: string, runGit?: Function }} options
 * @returns {string[]} Changed paths, repository-relative.
 * @throws {Error} When a SHA is not a commit SHA, when Git fails, or when Git
 * returns something else than text.
 */
export function changedPaths({ base, head, cwd = process.cwd(), runGit = execGit }) {
  for (const [name, value] of [
    ["base", base],
    ["head", head],
  ]) {
    if (!isSha(value)) {
      throw new Error(`the ${name} SHA is missing or is not a commit SHA`);
    }
  }
  return diffPaths(runGit, [`${base}...${head}`], cwd);
}

/**
 * Reads the merge commit checked out at HEAD and its two parents.
 *
 * @param {{ cwd?: string, runGit?: Function }} options
 * @returns {{ commit: string, base: string, head: string }} The merge commit,
 * its first parent (the base branch) and its second parent (the pull request).
 * @throws {Error} When HEAD is not a merge commit with two parents.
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
 * `expectHead` is the head commit the caller expects; a merge commit built from
 * another commit means the checkout is stale.
 * @returns {string[]} Changed paths, repository-relative.
 * @throws {Error} When HEAD is not a merge commit, when the checkout is stale,
 * or when Git fails.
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
  return diffPaths(runGit, [base, commit], cwd);
}

/**
 * Decides which jobs a range of commits needs.
 *
 * Every failure is fail-open: the returned flags then request the five jobs and
 * `warnings` says why, so that no check is ever skipped by a silent success.
 *
 * @param {{ base?: unknown, head?: unknown, cwd?: string, runGit?: Function }} options
 * @returns {{ flags: object, warnings: string[] }}
 */
export function detectChanges({ base, head, cwd = process.cwd(), runGit = execGit } = {}) {
  const warnings = [];
  for (const [name, value] of [
    ["base", base],
    ["head", head],
  ]) {
    if (!isSha(value)) {
      warnings.push(`the ${name} SHA is missing or is not a commit SHA`);
    }
  }
  if (warnings.length > 0) {
    return { flags: requestAllJobs(), warnings };
  }

  try {
    return summarize(changedPaths({ base, head, cwd, runGit }));
  } catch (error) {
    return { flags: requestAllJobs(), warnings: [`git diff failed: ${message(error)}`] };
  }
}

/**
 * Decides which jobs the pull request checked out at HEAD needs.
 *
 * Every failure is fail-open, like `detectChanges`: a missing parent, a stale
 * checkout, a Git error, an empty diff or an unknown path requests the five
 * jobs.
 *
 * @param {{ expectHead?: string | null, cwd?: string, runGit?: Function }} options
 * @returns {{ flags: object, warnings: string[] }}
 */
export function detectPullRequest({ expectHead = null, cwd = process.cwd(), runGit = execGit } = {}) {
  try {
    return summarize(pullRequestPaths({ cwd, runGit, expectHead }));
  } catch (error) {
    return { flags: requestAllJobs(), warnings: [`pull request detection failed: ${message(error)}`] };
  }
}

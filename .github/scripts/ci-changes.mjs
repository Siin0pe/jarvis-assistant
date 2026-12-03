// Change detector for the CI workflow (JAR-40, increment B).
//
// Three modes:
//   * `--pull-request [--expect-head <sha>]`: classify the paths a pull request
//     adds to its base branch, read from the merge commit that `actions/checkout`
//     leaves at HEAD;
//   * `--all`: request the five jobs without touching Git — the workflow uses it
//     on push to `main` and on `workflow_dispatch`;
//   * `--base <sha> --head <sha>`: classify the paths between two commits; kept
//     for the tests.
//
// The classification is deliberately conservative, and every failure mode is
// fail-open: a Git error, a missing or invalid SHA, an unexpectedly empty diff
// or an unknown path requests the five jobs. A detection failure exits 0 on
// purpose, because a required check that depends on a failed job is skipped
// without blocking the pull request. The one loud failure is an output that
// cannot be written: the workflow would then have no flag to read its step
// conditions from, so the step fails rather than running with every business
// step silently skipped.

import { appendFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

import {
  changedPaths,
  detectChanges,
  detectPullRequest,
  execGit,
  SHA_PATTERN,
} from "./ci-changes/git.mjs";

import {
  classifyPath,
  classifyPaths,
  requestAllJobs,
  unknownPaths,
} from "./ci-changes/classify.mjs";

export {
  changedPaths,
  detectChanges,
  detectPullRequest,
} from "./ci-changes/git.mjs";

export {
  classifyPath,
  classifyPaths,
  requestAllJobs,
  unknownPaths,
} from "./ci-changes/classify.mjs";

/** Keys written for GitHub Actions, the `all` shortcut first. */
export const OUTPUT_KEYS = ["all", "rust", "frontend", "msrv", "supplyChain", "tauriBuild"];

const OPTIONS = new Map([
  ["--base", "base"],
  ["--head", "head"],
  ["--expect-head", "expectHead"],
]);

/**
 * Parses the command line.
 *
 * `--all` and `--pull-request` are mutually exclusive and take no value;
 * `--base` and `--head` are only valid in the two-commit mode, where both are
 * required. `--expect-head` guards `--pull-request` against a stale checkout.
 * Problems are collected instead of thrown, so that the caller can fail open.
 *
 * @param {unknown} argv Arguments that follow the script name.
 * @returns {{
 *   mode: "all" | "pullRequest" | "range" | null,
 *   base: string | null,
 *   head: string | null,
 *   expectHead: string | null,
 *   errors: string[],
 * }}
 */
export function parseArgs(argv) {
  const values = { mode: "range", base: null, head: null, expectHead: null };
  if (!Array.isArray(argv)) {
    return { mode: null, base: null, head: null, expectHead: null, errors: ["no argument was given"] };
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
  if (modes.size > 0 && (seen.has("base") || seen.has("head"))) {
    errors.push("--base and --head are only valid without --all or --pull-request");
  }
  if (modes.has("--all") && seen.has("expectHead")) {
    errors.push("--all does not take --expect-head");
  }
  if (modes.size > 0) {
    values.mode = modes.has("--all") ? "all" : "pullRequest";
  } else {
    for (const [name, option] of OPTIONS) {
      if (option !== "expectHead" && !seen.has(option)) {
        errors.push(`${name} is missing`);
      }
    }
  }

  return { ...values, errors };
}

/**
 * Renders the flags as GitHub Actions output lines.
 *
 * @param {object} flags Flags returned by `classifyPaths` or `requestAllJobs`.
 * @returns {string} One `key=value` line per key, with a trailing newline.
 */
export function formatOutputs(flags) {
  return `${OUTPUT_KEYS.map((key) => `${key}=${flags[key] === true}`).join("\n")}\n`;
}

/**
 * Writes the flags to the `GITHUB_OUTPUT` file when the variable is set, and to
 * standard output otherwise.
 *
 * @param {object} flags Flags to write.
 * @param {{ env?: object, stdout?: { write: Function } }} options
 * @throws {Error} When the `GITHUB_OUTPUT` file cannot be written.
 */
export function writeOutputs(flags, { env = process.env, stdout = process.stdout } = {}) {
  const text = formatOutputs(flags);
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
 * @returns {number} The exit code: 0 when the flags were written, 1 when the
 * outputs could not be written, because the workflow would then have no flag
 * to request a job.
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
  let flags;
  let warnings;
  if (parsed.errors.length > 0) {
    flags = requestAllJobs();
    warnings = parsed.errors.map((error) => `argument problem: ${error}`);
  } else if (parsed.mode === "all") {
    flags = requestAllJobs();
    warnings = [];
  } else if (parsed.mode === "pullRequest") {
    ({ flags, warnings } = detectPullRequest({ expectHead: parsed.expectHead, cwd, runGit }));
  } else {
    ({ flags, warnings } = detectChanges({ base: parsed.base, head: parsed.head, cwd, runGit }));
  }

  for (const warning of warnings) {
    stderr.write(`ci-changes: warning: ${warning}\n`);
  }

  try {
    writeOutputs(flags, { env, stdout });
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    stderr.write(`ci-changes: error: cannot write the outputs: ${message}\n`);
    stdout.write(formatOutputs(flags));
    return 1;
  }

  const requested = OUTPUT_KEYS.filter((key) => key !== "all" && flags[key]);
  stderr.write(`ci-changes: requested job(s): ${requested.length > 0 ? requested.join(", ") : "none"}\n`);
  return 0;
}

function runCli() {
  try {
    return main();
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`ci-changes: error: ${message}`);
    // An unexpected failure must not skip a check: request every job.
    try {
      writeOutputs(requestAllJobs());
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

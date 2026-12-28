// Guard for the release workflows (`release.yml`, `plugins-release.yml`):
// before anything is built or signed, the tagged commit must have a passing
// `ci.yml` run triggered by a `push` to `main`. A missing, running, cancelled,
// failed or unreadable response refuses the release (fail closed).
//
// Usage: node .github/scripts/release-ci.mjs <owner/repo> <sha>
// Needs `GH_TOKEN` with `actions: read` in the environment.

import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const WORKFLOW = "ci.yml";
export const BRANCH = "main";
export const EVENT = "push";
export const REPO_PATTERN = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
export const SHA_PATTERN = /^[0-9a-f]{40}$/i;

/** The GitHub REST API path listing `ci.yml` push runs on `main` for `sha`. */
export function runsEndpoint(repo, sha) {
  if (typeof repo !== "string" || !REPO_PATTERN.test(repo)) {
    throw new Error(`expected an owner/repo slug, got ${JSON.stringify(repo)}`);
  }
  if (typeof sha !== "string" || !SHA_PATTERN.test(sha)) {
    throw new Error(`expected a 40-character commit SHA, got ${JSON.stringify(sha)}`);
  }
  return `repos/${repo}/actions/workflows/${WORKFLOW}/runs?head_sha=${sha.toLowerCase()}&event=${EVENT}&branch=${BRANCH}&per_page=100`;
}

/**
 * Finds a completed, successful `ci.yml` `push` run on `main` for `sha`, or
 * `null` when none matches.
 */
export function findPassingRun(runs, sha) {
  if (!Array.isArray(runs)) {
    throw new Error("unreadable CI runs response: expected a workflow_runs array");
  }
  if (typeof sha !== "string" || !SHA_PATTERN.test(sha)) {
    throw new Error(`expected a 40-character commit SHA, got ${JSON.stringify(sha)}`);
  }
  const expectedSha = sha.toLowerCase();
  return (
    runs.find(
      (run) =>
        run !== null &&
        typeof run === "object" &&
        run.status === "completed" &&
        run.conclusion === "success" &&
        run.event === EVENT &&
        run.head_branch === BRANCH &&
        typeof run.head_sha === "string" &&
        run.head_sha.toLowerCase() === expectedSha,
    ) ?? null
  );
}

/**
 * Parses `payload` (JSON text or decoded API object) and returns the passing
 * run for `sha`, or throws when no passing run exists or the payload cannot be
 * read.
 */
export function verifyCiSucceeded(payload, sha) {
  let decoded = payload;
  if (typeof payload === "string") {
    try {
      decoded = JSON.parse(payload);
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      throw new Error(`unreadable CI runs response: ${detail}`);
    }
  }
  if (decoded === null || typeof decoded !== "object" || !Array.isArray(decoded.workflow_runs)) {
    throw new Error("unreadable CI runs response: expected a workflow_runs array");
  }

  const passing = findPassingRun(decoded.workflow_runs, sha);
  if (passing !== null) {
    return passing;
  }

  if (decoded.workflow_runs.length === 0) {
    throw new Error(
      `no ${WORKFLOW} ${EVENT} run on ${BRANCH} found for ${sha}: wait for CI to finish or re-run it, then re-run this release`,
    );
  }

  const states = decoded.workflow_runs.map((run) => {
    if (run === null || typeof run !== "object") return "invalid";
    return run.status === "completed" ? (run.conclusion ?? "unknown") : (run.status ?? "unknown");
  });
  throw new Error(
    `CI has not succeeded on ${BRANCH} for ${sha} (found: ${states.join(", ")}): wait for CI to pass or re-run it, then re-run this release`,
  );
}

function fetchRuns(repo, sha) {
  const endpoint = runsEndpoint(repo, sha);
  try {
    return execFileSync("gh", ["api", endpoint], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (error) {
    const stderr = typeof error?.stderr === "string" ? error.stderr.trim() : "";
    const detail = stderr || (error instanceof Error ? error.message : String(error));
    throw new Error(`failed to query CI runs from GitHub API: ${detail}`);
  }
}

function main(argv) {
  if (argv.length !== 2) {
    throw new Error("usage: node .github/scripts/release-ci.mjs <owner/repo> <sha>");
  }
  const [repo, sha] = argv;
  const raw = fetchRuns(repo, sha);
  const run = verifyCiSucceeded(raw, sha);
  console.log(`CI run ${run.id ?? "(unknown)"} succeeded on ${BRANCH} for ${sha}`);
}

const isDirectRun =
  process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (isDirectRun) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}

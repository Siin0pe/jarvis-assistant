import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { runsEndpoint, verifyCiSucceeded } from "./release-ci.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SHA = "cdc12bc60123456789abcdef0123456789abcdef";
const OTHER_SHA = "0000000000000000000000000000000000000000";

function run(overrides = {}) {
  return {
    id: 42,
    status: "completed",
    conclusion: "success",
    event: "push",
    head_branch: "main",
    head_sha: SHA,
    ...overrides,
  };
}

test("builds the GitHub API endpoint for ci.yml push runs on main", () => {
  assert.equal(
    runsEndpoint("owner/repo", SHA.toUpperCase()),
    `repos/owner/repo/actions/workflows/ci.yml/runs?head_sha=${SHA}&event=push&branch=main&per_page=100`,
  );
  assert.throws(() => runsEndpoint("not-a-repo", SHA), /owner\/repo/);
  assert.throws(() => runsEndpoint("owner/repo", "cdc12bc6"), /40-character commit SHA/);
});

test("accepts a completed successful push run on main for the tagged commit", () => {
  const passed = verifyCiSucceeded({ workflow_runs: [run()] }, SHA);
  assert.equal(passed.id, 42);

  // An earlier cancelled run beside a later successful run still passes.
  const afterRerun = verifyCiSucceeded(
    JSON.stringify({
      workflow_runs: [
        run({ id: 41, conclusion: "cancelled" }),
        run({ id: 43, conclusion: "success" }),
      ],
    }),
    SHA,
  );
  assert.equal(afterRerun.id, 43);
});

test("refuses when no run exists for the commit", () => {
  assert.throws(
    () => verifyCiSucceeded({ workflow_runs: [] }, SHA),
    /no ci\.yml push run on main found/,
  );
});

test("refuses running, queued, cancelled and failed runs", () => {
  for (const candidate of [
    run({ status: "in_progress", conclusion: null }),
    run({ status: "queued", conclusion: null }),
    run({ status: "completed", conclusion: "cancelled" }),
    run({ status: "completed", conclusion: "failure" }),
    run({ status: "completed", conclusion: "timed_out" }),
    run({ status: "completed", conclusion: "skipped" }),
  ]) {
    assert.throws(
      () => verifyCiSucceeded({ workflow_runs: [candidate] }, SHA),
      /CI has not succeeded/,
      `${candidate.status}/${candidate.conclusion}`,
    );
  }
});

test("fails closed on runs for another commit, event or branch", () => {
  for (const candidate of [
    run({ head_sha: OTHER_SHA }),
    run({ event: "pull_request" }),
    run({ event: "workflow_dispatch" }),
    run({ head_branch: "feat/other" }),
  ]) {
    assert.throws(
      () => verifyCiSucceeded({ workflow_runs: [candidate] }, SHA),
      /CI has not succeeded/,
    );
  }
});

test("fails closed on unreadable or malformed API responses", () => {
  for (const bad of ["not json", "", null, {}, { message: "Forbidden" }, { workflow_runs: null }]) {
    assert.throws(() => verifyCiSucceeded(bad, SHA), /unreadable CI runs response/);
  }
});

test("both release workflows run the CI guard with actions: read", () => {
  for (const file of ["release.yml", "plugins-release.yml"]) {
    const workflow = readFileSync(join(HERE, "..", "workflows", file), "utf8");
    assert.match(workflow, /actions:\s*read/, `${file}: missing actions: read permission`);
    assert.match(workflow, /GH_TOKEN:\s*\$\{\{\s*secrets\.GITHUB_TOKEN\s*\}\}/, `${file}: missing GH_TOKEN`);
    const nodePos = workflow.indexOf("uses: actions/setup-node@");
    const guardPos = workflow.indexOf('node .github/scripts/release-ci.mjs "$GITHUB_REPOSITORY" "$GITHUB_SHA"');
    assert.ok(guardPos > 0, `${file}: missing release-ci.mjs step`);
    assert.ok(nodePos > 0 && nodePos < guardPos, `${file}: Node.js must be set up before release-ci.mjs`);
  }
});

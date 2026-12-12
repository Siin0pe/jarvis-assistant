import assert from "node:assert/strict";
import test from "node:test";

import {
  detectPullRequest,
  mergeCommit,
  pullRequestPaths,
} from "./git.mjs";

const BASE = "a".repeat(40);
const HEAD = "b".repeat(40);
const MERGE = "c".repeat(40);

const EVERY = { all: true, rust: true, frontend: true, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, tauriBuildLinux: true, coverage: true };
const RUST_MS_TAURI = { all: false, rust: true, frontend: false, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, tauriBuildLinux: true, coverage: true };

// Git as a pull request checkout answers: the merge commit and its parents,
// then `diff` answers what `diff` returns.
function pullRequestGit(diff) {
  return (args, options) => (args[0] === "rev-list" ? `${MERGE} ${BASE} ${HEAD}\n` : diff(args, options));
}

test("lists the changed paths with git diff --name-only between the base and the merge commit", () => {
  const calls = [];
  const runGit = pullRequestGit((args, options) => {
    calls.push({ args, options });
    return "docs/architecture.md\0crates/jarvis-core/src/lib.rs\0";
  });

  const { flags, warnings } = detectPullRequest({ cwd: "/repo", runGit });

  assert.deepEqual(flags, RUST_MS_TAURI);
  assert.deepEqual(warnings, []);
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0].args.slice(-2), [BASE, MERGE]);
  for (const argument of ["diff", "--name-only", "--no-renames", "-z"]) {
    assert.ok(calls[0].args.includes(argument), argument);
  }
  assert.equal(calls[0].options.cwd, "/repo");
});

test("splits the NUL-separated output of git", () => {
  const paths = pullRequestPaths({
    runGit: pullRequestGit(() => "docs/with space.md\0crates/jarvis-core/src/lib.rs\0"),
  });
  assert.deepEqual(paths, ["docs/with space.md", "crates/jarvis-core/src/lib.rs"]);
});

test("requests every job when git diff fails", () => {
  const runGit = pullRequestGit(() => {
    throw new Error("fatal: bad object");
  });
  const { flags, warnings } = detectPullRequest({ runGit });
  assert.deepEqual(flags, EVERY);
  assert.equal(warnings.length, 1);
  assert.match(warnings[0], /pull request detection failed: fatal: bad object/);
});

test("requests every job when git returns something else than text", () => {
  const { flags, warnings } = detectPullRequest({ runGit: pullRequestGit(() => undefined) });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings.join("\n"), /something else than text/);
});

test("requests every job when the diff is empty", () => {
  const { flags, warnings } = detectPullRequest({ runGit: pullRequestGit(() => "") });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings.join("\n"), /no changed path/);
});

test("requests every job when the diff holds an unknown path", () => {
  const { flags, warnings } = detectPullRequest({
    runGit: pullRequestGit(() => "docs/architecture.md\0rustfmt.toml\0"),
  });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings.join("\n"), /unknown path\(s\): "rustfmt\.toml"/);
});

test("reads the merge commit checked out at HEAD and its two parents", () => {
  const runGit = () => `${MERGE} ${BASE} ${HEAD}\n`;
  const merge = mergeCommit({ runGit });
  assert.deepEqual(merge, { commit: MERGE, base: BASE, head: HEAD });
});

test("refuses a HEAD that is not a merge commit with two parents", () => {
  for (const output of [`${MERGE} ${BASE}\n`, `${MERGE} ${BASE} ${HEAD} ${MERGE}\n`, "not a sha at all\n"]) {
    assert.throws(() => mergeCommit({ runGit: () => output }), /not a merge commit/);
  }
});

test("lists the paths a pull request adds to its base branch", () => {
  const calls = [];
  const runGit = (args) => {
    calls.push(args);
    return args[0] === "rev-list"
      ? `${MERGE} ${BASE} ${HEAD}`
      : "docs/architecture.md\0";
  };

  const paths = pullRequestPaths({ runGit, expectHead: HEAD });

  assert.deepEqual(paths, ["docs/architecture.md"]);
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1].slice(-2), [BASE, MERGE]);
});

test("refuses a pull request whose merge commit was built from another head", () => {
  const runGit = () => `${MERGE} ${BASE} ${HEAD}`;
  assert.throws(() => pullRequestPaths({ runGit, expectHead: "d".repeat(40) }), /was built from/);
});

test("fails open when the pull request detection fails", () => {
  const runGit = () => {
    throw new Error("fatal: not a git repository");
  };
  const { flags, warnings } = detectPullRequest({ runGit });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings[0], /pull request detection failed/);
});

test("fails open when the expected head is not a SHA", () => {
  const { flags, warnings } = detectPullRequest({ runGit: () => `${MERGE} ${BASE} ${HEAD}`, expectHead: "HEAD" });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings[0], /pull request detection failed/);
});

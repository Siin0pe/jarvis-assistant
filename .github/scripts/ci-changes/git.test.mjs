import assert from "node:assert/strict";
import test from "node:test";

import {
  changedPaths,
  detectChanges,
  detectPullRequest,
  mergeCommit,
  pullRequestPaths,
} from "./git.mjs";

const BASE = "a".repeat(40);
const HEAD = "b".repeat(40);
const MERGE = "c".repeat(40);

const EVERY = { all: true, rust: true, frontend: true, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const RUST_MS_TAURI = { all: false, rust: true, frontend: false, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };

function fakeGit(paths) {
  return () => `${paths.map((path) => `${path}\0`).join("")}`;
}

test("lists the changed paths with git diff --name-only between the merge base and the head", () => {
  const calls = [];
  const runGit = (args, options) => {
    calls.push({ args, options });
    return "docs/architecture.md\0crates/jarvis-core/src/lib.rs\0";
  };

  const { flags, warnings } = detectChanges({ base: BASE, head: HEAD, cwd: "/repo", runGit });

  assert.deepEqual(flags, RUST_MS_TAURI);
  assert.deepEqual(warnings, []);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].args.at(-1), `${BASE}...${HEAD}`);
  for (const argument of ["diff", "--name-only", "--no-renames", "-z"]) {
    assert.ok(calls[0].args.includes(argument), argument);
  }
  assert.equal(calls[0].options.cwd, "/repo");
});

test("splits the NUL-separated output of git", () => {
  const paths = changedPaths({
    base: BASE,
    head: HEAD,
    runGit: () => "docs/with space.md\0crates/jarvis-core/src/lib.rs\0",
  });
  assert.deepEqual(paths, ["docs/with space.md", "crates/jarvis-core/src/lib.rs"]);
});

test("requests every job when git fails", () => {
  const runGit = () => {
    throw new Error("fatal: Invalid symmetric difference expression");
  };
  const { flags, warnings } = detectChanges({ base: BASE, head: HEAD, runGit });
  assert.deepEqual(flags, EVERY);
  assert.equal(warnings.length, 1);
  assert.match(warnings[0], /git diff failed/);
});

test("requests every job when git returns something else than text", () => {
  const { flags, warnings } = detectChanges({ base: BASE, head: HEAD, runGit: () => undefined });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings.join("\n"), /git diff failed/);
});

test("requests every job when a SHA is missing or invalid, without calling git", () => {
  const cases = [
    { base: BASE, head: undefined, pattern: /head SHA/ },
    { base: null, head: HEAD, pattern: /base SHA/ },
    { base: "origin/main", head: HEAD, pattern: /base SHA/ },
    { base: BASE, head: "--upload-pack=evil", pattern: /head SHA/ },
  ];
  for (const { base, head, pattern } of cases) {
    let called = false;
    const runGit = () => {
      called = true;
      return "";
    };
    const { flags, warnings } = detectChanges({ base, head, runGit });
    assert.deepEqual(flags, EVERY, JSON.stringify({ base, head }));
    assert.equal(called, false, JSON.stringify({ base, head }));
    assert.match(warnings.join("\n"), pattern);
  }
  assert.deepEqual(detectChanges().flags, EVERY);
});

test("requests every job when the diff is empty", () => {
  const { flags, warnings } = detectChanges({ base: BASE, head: HEAD, runGit: () => "" });
  assert.deepEqual(flags, EVERY);
  assert.match(warnings.join("\n"), /no changed path/);
});

test("requests every job when the diff holds an unknown path", () => {
  const { flags, warnings } = detectChanges({
    base: BASE,
    head: HEAD,
    runGit: fakeGit(["docs/architecture.md", "rustfmt.toml"]),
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

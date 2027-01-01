import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  detectPullRequest,
  formatOutputs,
  isDocPath,
  mergeCommit,
  needsCode,
  parseArgs,
  pullRequestPaths,
  writeOutputs,
} from "./ci-changes.mjs";
import { cleanGitEnv } from "./support/git-env.mjs";

const SCRIPT = fileURLToPath(new URL("./ci-changes.mjs", import.meta.url));
const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));

const BASE = "a".repeat(40);
const HEAD = "b".repeat(40);
const MERGE = "c".repeat(40);

const GIT_ENV = cleanGitEnv({
  GIT_AUTHOR_NAME: "Jarvis CI",
  GIT_AUTHOR_EMAIL: "ci@example.invalid",
  GIT_COMMITTER_NAME: "Jarvis CI",
  GIT_COMMITTER_EMAIL: "ci@example.invalid",
});

function git(cwd, args) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    env: GIT_ENV,
  }).trim();
}

function temporaryDirectory(t, prefix) {
  const directory = mkdtempSync(join(tmpdir(), prefix));
  t.after(() => rmSync(directory, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }));
  return directory;
}

function write(directory, path, content) {
  const target = join(directory, path);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, content, "utf8");
}

function createRepository(t) {
  const directory = temporaryDirectory(t, "jarvis-ci-changes-");
  git(directory, ["init", "--quiet"]);
  write(directory, "README.md", "# jarvis\n");
  write(directory, "docs/architecture.md", "base\n");
  write(directory, "crates/jarvis-core/src/lib.rs", "// base\n");
  write(directory, "mystery.txt", "base\n");
  git(directory, ["add", "--all"]);

  const commit = (message) => {
    git(directory, ["-c", "commit.gpgsign=false", "commit", "--quiet", "--message", message]);
    return git(directory, ["rev-parse", "HEAD"]);
  };

  return {
    directory,
    base: commit("base"),
    commit,
    git: (args) => git(directory, args),
    write: (path, content) => write(directory, path, content),
  };
}

// Creates the merge commit that `actions/checkout` leaves at HEAD on a
// `pull_request` event: one commit on a branch, merged into a branch created
// from the base.
function createPullRequest(t) {
  const repository = createRepository(t);
  repository.git(["checkout", "--quiet", "-b", "pr"]);
  return repository;
}

function mergePullRequest(repository, message) {
  const head = repository.commit(message);
  repository.git(["checkout", "--quiet", "--detach", repository.base]);
  repository.git(["checkout", "--quiet", "-b", "main"]);
  repository.git(["merge", "--quiet", "--no-ff", "--no-edit", "--message", "merge pr", "pr"]);
  return head;
}

function docsPullRequest(t) {
  const repository = createPullRequest(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  const head = mergePullRequest(repository, "docs");
  return { repository, args: ["--pull-request", "--expect-head", head] };
}

function runCli(cwd, args, extra = {}) {
  const env = cleanGitEnv();
  delete env.GITHUB_OUTPUT;
  const result = spawnSync(process.execPath, [SCRIPT, ...args], {
    cwd,
    encoding: "utf8",
    env: { ...env, ...extra },
  });
  assert.equal(result.error, undefined);
  return result;
}

function pullRequestGit(diff) {
  return (args, options) => (args[0] === "rev-list" ? `${MERGE} ${BASE} ${HEAD}\n` : diff(args, options));
}

function readLines(path) {
  return readFileSync(join(REPOSITORY, path), "utf8").split(/\r?\n/);
}

test("classifies documentation and agent files as docs-only", () => {
  const docs = [
    "README.md",
    "LICENSE",
    ".github/pull_request_template.md",
    ".github/renovate.json",
    "docs/architecture.md",
    "docs/decisions/ADR-0250-development-and-ci.md",
    "docs/rules/code.md",
    "AGENTS.md",
    "CLAUDE.md",
    "crates/jarvis-voice/AGENTS.md",
    "crates/jarvis-shell/CLAUDE.md",
    "plugins/AGENTS.md",
  ];
  for (const path of docs) {
    assert.equal(isDocPath(path), true, path);
    assert.equal(needsCode([path]), false, path);
  }
  assert.equal(needsCode(docs), false);
});

test("treats code, config, workflows, unknown and unsafe paths as code", () => {
  const nonDocs = [
    "crates/jarvis-core/src/lib.rs",
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "deny.toml",
    "clippy.toml",
    ".github/workflows/ci.yml",
    ".github/actions/detect/action.yml",
    ".github/scripts/ci-changes.mjs",
    "plugins/files/README.md",
    "renovate.json",
    ".github/renovate.json5",
    "mystery.txt",
    "rustfmt.toml",
    "/etc/passwd",
    "../secrets.txt",
    "docs/../../crates/jarvis-core/src/lib.rs",
    "docs\\..\\crates\\jarvis-core\\src\\lib.rs",
    "docs//architecture.md",
    "docs/",
    "",
    42,
    null,
  ];
  for (const path of nonDocs) {
    assert.equal(isDocPath(path), false, JSON.stringify(path));
    assert.equal(needsCode([path]), true, JSON.stringify(path));
  }
  assert.equal(needsCode(["docs/architecture.md", "mystery.txt"]), true);
});

test("treats an empty or invalid path list as code", () => {
  assert.equal(needsCode([]), true);
  assert.equal(needsCode(undefined), true);
  assert.equal(needsCode(null), true);
  assert.equal(needsCode("docs/architecture.md"), true);
});

test("parses the all and pull-request modes", () => {
  assert.deepEqual(parseArgs(["--all"]), {
    mode: "all",
    expectHead: null,
    errors: [],
  });
  assert.deepEqual(parseArgs(["--pull-request"]), {
    mode: "pullRequest",
    expectHead: null,
    errors: [],
  });
  assert.deepEqual(parseArgs(["--pull-request", `--expect-head=${HEAD}`]), {
    mode: "pullRequest",
    expectHead: HEAD,
    errors: [],
  });
});

test("reports every argument problem instead of guessing", () => {
  const cases = [
    [[], /--all or --pull-request is missing/],
    [["--expect-head", HEAD], /--all or --pull-request is missing/],
    [["--pull-request", "--expect-head"], /--expect-head needs a commit SHA/],
    [["--pull-request", "--expect-head="], /--expect-head needs a commit SHA/],
    [["--pull-request", "--expect-head", "HEAD~1"], /--expect-head is not a commit SHA/],
    [["--pull-request", "--expect-head", "--upload-pack=evil"], /--expect-head is not a commit SHA/],
    [["--pull-request", "--expect-head", HEAD, "--expect-head", HEAD], /--expect-head was given more than once/],
    [["--all", "--pull-request"], /--all and --pull-request cannot be combined/],
    [["--pull-request", "--base", BASE], /unknown argument/],
    [["--all", "--expect-head", HEAD], /--all does not take --expect-head/],
    [["--pull-request", "--expect-head", "main"], /--expect-head is not a commit SHA/],
    [["--all=x"], /--all does not take a value/],
    [[BASE, HEAD], /unknown argument/],
    [undefined, /no argument was given/],
  ];
  for (const [argv, pattern] of cases) {
    const parsed = parseArgs(argv);
    assert.ok(parsed.errors.some((error) => pattern.test(error)), `${JSON.stringify(argv)}: ${JSON.stringify(parsed.errors)}`);
  }
  assert.equal(parseArgs(["--pull-request", "--expect-head", "main"]).expectHead, null);
});

test("formats and writes the single code output", (t) => {
  assert.equal(formatOutputs(true), "code=true\n");
  assert.equal(formatOutputs(false), "code=false\n");

  const target = join(temporaryDirectory(t, "jarvis-ci-output-"), "github-output.txt");
  writeFileSync(target, "previous=1\n", "utf8");

  const written = [];
  writeOutputs(true, {
    env: { GITHUB_OUTPUT: target },
    stdout: { write: (text) => written.push(text) },
  });
  assert.equal(readFileSync(target, "utf8"), "previous=1\ncode=true\n");
  assert.deepEqual(written, []);

  for (const env of [{}, { GITHUB_OUTPUT: "" }]) {
    const out = [];
    writeOutputs(false, { env, stdout: { write: (text) => out.push(text) } });
    assert.deepEqual(out, ["code=false\n"]);
  }
});

test("diffs the base and merge commit with --no-renames and -z", () => {
  const calls = [];
  const runGit = pullRequestGit((args, options) => {
    calls.push({ args, options });
    return "docs/with space.md\0crates/jarvis-core/src/lib.rs\0";
  });

  const result = detectPullRequest({ cwd: "/repo", runGit, expectHead: HEAD });

  assert.equal(result.code, true);
  assert.deepEqual(result.warnings, []);
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0].args.slice(-2), [BASE, MERGE]);
  for (const argument of ["diff", "--name-only", "--no-renames", "-z"]) {
    assert.ok(calls[0].args.includes(argument), argument);
  }
  assert.equal(calls[0].options.cwd, "/repo");
  assert.deepEqual(
    pullRequestPaths({ runGit: pullRequestGit(() => "docs/with space.md\0README.md\0"), expectHead: HEAD }),
    ["docs/with space.md", "README.md"],
  );
});

test("reads the merge commit and refuses a non-merge HEAD or mismatched head", () => {
  assert.deepEqual(mergeCommit({ runGit: () => `${MERGE} ${BASE} ${HEAD}\n` }), {
    commit: MERGE,
    base: BASE,
    head: HEAD,
  });
  for (const output of [`${MERGE} ${BASE}\n`, `${MERGE} ${BASE} ${HEAD} ${MERGE}\n`]) {
    assert.throws(() => mergeCommit({ runGit: () => output }), /not a merge commit/);
  }
  // Three words, so the parent count passes and only the SHA check refuses it.
  assert.throws(() => mergeCommit({ runGit: () => "not a sha\n" }), /unexpected revision/);
  assert.throws(
    () => pullRequestPaths({ runGit: () => `${MERGE} ${BASE} ${HEAD}`, expectHead: "d".repeat(40) }),
    /was built from/,
  );
});

test("fails open on git errors, non-text git output, empty diff and invalid expectHead", () => {
  const onError = detectPullRequest({
    runGit: pullRequestGit(() => {
      throw new Error("fatal: bad object");
    }),
  });
  assert.equal(onError.code, true);
  assert.match(onError.warnings[0], /pull request detection failed: fatal: bad object/);

  const onNonText = detectPullRequest({ runGit: pullRequestGit(() => undefined) });
  assert.equal(onNonText.code, true);
  assert.match(onNonText.warnings[0], /something else than text/);

  const onEmpty = detectPullRequest({ runGit: pullRequestGit(() => "") });
  assert.equal(onEmpty.code, true);
  assert.match(onEmpty.warnings[0], /no changed path/);

  const onBadHead = detectPullRequest({ runGit: () => `${MERGE} ${BASE} ${HEAD}`, expectHead: "HEAD" });
  assert.equal(onBadHead.code, true);
  assert.match(onBadHead.warnings[0], /pull request detection failed/);
});

test("CLI outputs code=false for a documentation-only pull request", (t) => {
  const { repository, args } = docsPullRequest(t);

  const result = runCli(repository.directory, args);

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=false\n");
});

test("CLI outputs code=false for an agent rules pull request", (t) => {
  const repository = createPullRequest(t);
  repository.write("crates/jarvis-core/AGENTS.md", "# rules\n");
  repository.write("docs/rules/code.md", "# code\n");
  repository.git(["add", "--all"]);
  const head = mergePullRequest(repository, "agent docs");

  const result = runCli(repository.directory, ["--pull-request", "--expect-head", head]);

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=false\n");
});

test("CLI outputs code=true for a code or unknown file pull request", (t) => {
  for (const path of ["crates/jarvis-core/src/lib.rs", ".github/workflows/ci.yml", "mystery.txt"]) {
    const repository = createPullRequest(t);
    repository.write(path, "changed\n");
    repository.git(["add", "--all"]);
    const head = mergePullRequest(repository, `change ${path}`);

    const result = runCli(repository.directory, ["--pull-request", "--expect-head", head]);

    assert.equal(result.status, 0, path);
    assert.equal(result.stdout, "code=true\n", path);
  }
});

test("CLI outputs code=true when code or an unknown file is renamed into docs", (t) => {
  const repository = createPullRequest(t);
  repository.git(["mv", "crates/jarvis-core/src/lib.rs", "docs/moved.md"]);
  const head = mergePullRequest(repository, "rename code to docs");

  const result = runCli(repository.directory, ["--pull-request", "--expect-head", head]);

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=true\n");
});

test("CLI outputs code=true when the diff is empty", (t) => {
  const repository = createPullRequest(t);
  repository.git(["-c", "commit.gpgsign=false", "commit", "--quiet", "--allow-empty", "--message", "empty"]);
  const head = repository.git(["rev-parse", "HEAD"]);
  repository.git(["checkout", "--quiet", "--detach", repository.base]);
  repository.git(["checkout", "--quiet", "-b", "main"]);
  repository.git(["merge", "--quiet", "--no-ff", "--no-edit", "--message", "merge pr", "pr"]);

  const result = runCli(repository.directory, ["--pull-request", "--expect-head", head]);

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=true\n");
  assert.match(result.stderr, /no changed path/);
});

test("CLI outputs code=true when the pull request checkout head differs", (t) => {
  const repository = createPullRequest(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  mergePullRequest(repository, "docs");

  const stale = "d".repeat(40);
  const result = runCli(repository.directory, ["--pull-request", "--expect-head", stale]);

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=true\n");
  assert.match(result.stderr, /was built from/);
  assert.match(result.stderr, new RegExp(stale));
});

test("CLI outputs code=true on invalid arguments, non-merge HEAD or outside Git", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  repository.commit("docs");

  for (const args of [
    [],
    ["--base", repository.base],
    ["--pull-request", "--expect-head", "HEAD"],
    ["--pull-request"],
  ]) {
    const result = runCli(repository.directory, args);
    assert.equal(result.status, 0, JSON.stringify(args));
    assert.equal(result.stdout, "code=true\n", JSON.stringify(args));
  }

  const outside = temporaryDirectory(t, "jarvis-ci-changes-");
  const result = runCli(outside, ["--pull-request"]);
  assert.equal(result.status, 0);
  assert.equal(result.stdout, "code=true\n");
  assert.match(result.stderr, /pull request detection failed/);
});

test("CLI --all outputs code=true without touching Git", (t) => {
  const directory = temporaryDirectory(t, "jarvis-ci-changes-");
  const target = join(directory, "github-output.txt");

  const result = runCli(directory, ["--all"], { GITHUB_OUTPUT: target });

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "");
  assert.doesNotMatch(result.stderr, /warning/);
  assert.equal(readFileSync(target, "utf8"), "code=true\n");
});

test("CLI writes to GITHUB_OUTPUT and fails loudly when it cannot", (t) => {
  const { repository, args } = docsPullRequest(t);
  const target = join(repository.directory, "github-output.txt");

  const ok = runCli(repository.directory, args, { GITHUB_OUTPUT: target });
  assert.equal(ok.status, 0);
  assert.equal(ok.stdout, "");
  assert.equal(readFileSync(target, "utf8"), "code=false\n");

  const missing = join(repository.directory, "missing-directory", "github-output.txt");
  const failed = runCli(repository.directory, args, { GITHUB_OUTPUT: missing });
  assert.equal(failed.status, 1);
  assert.equal(failed.stdout, "code=false\n");
  assert.match(failed.stderr, /cannot write the outputs/);
});

test("the detect action exposes only the code output", () => {
  const declared = [];
  let key = null;
  for (const line of readLines(".github/actions/detect/action.yml")) {
    const name = line.match(/^  ([A-Za-z]+):$/);
    if (name) {
      key = name[1];
    }
    const value = line.match(/^    value: \$\{\{ steps\.detect\.outputs\.([A-Za-z]+) \}\}$/);
    if (value) {
      assert.equal(value[1], key, `output ${key} reads ${value[1]}`);
      declared.push(key);
    }
  }
  assert.deepEqual(declared, ["code"]);
});

test("workflow jobs wire the detector, the Rust gate, module-cycles, supply-chain, the release profile and coverage", () => {
  const jobs = new Map();
  let job = null;
  let inJobs = false;
  let currentStep = null;
  for (const line of readLines(".github/workflows/ci.yml")) {
    if (/^\S/.test(line)) {
      inJobs = line === "jobs:";
      job = null;
      currentStep = null;
      continue;
    }
    const id = inJobs ? line.match(/^  ([a-z][a-z-]*):$/) : null;
    if (id) {
      job = { name: null, needs: null, jobIf: null, lines: [], detects: false, reads: new Set(), steps: [], profile: [] };
      jobs.set(id[1], job);
      currentStep = null;
      continue;
    }
    if (!job) continue;
    job.lines.push(line.trim());

    const jobName = line.match(/^    name: (.+)$/);
    if (jobName) job.name = jobName[1].trim();
    const needs = line.match(/^    needs: (.+)$/);
    if (needs) job.needs = needs[1].trim();
    const jobIf = line.match(/^    if: (.+)$/);
    if (jobIf) job.jobIf = jobIf[1].trim();
    const profile = line.match(/^      (CARGO_PROFILE_RELEASE_\w+): (.+)$/);
    if (profile) job.profile.push(`${profile[1]}=${profile[2]}`);

    if (/^      - /.test(line)) {
      currentStep = { hasIf: false, run: "" };
      job.steps.push(currentStep);
    }
    if (currentStep) {
      if (/^        if: /.test(line)) currentStep.hasIf = true;
      const run = line.match(/^        run: (.+)$/);
      if (run) currentStep.run = run[1].trim();
    }
    if (line.includes("uses: ./.github/actions/detect")) {
      job.detects = true;
    }
    for (const read of line.matchAll(/steps\.changes\.outputs\.([A-Za-z]+)/g)) {
      job.reads.add(read[1]);
    }
  }

  // Branch protection requires these names: a job removed or renamed, or one
  // skipped by a job-level `if` (reported as success), stops blocking.
  assert.deepEqual(
    [...jobs.values()].map((each) => each.name),
    ["Rust lint", "Rust tests", "Rust", "Module cycles", "Frontend", "Supply chain", "Tauri build", "Rust (Linux)", "Tauri build (Linux)", "Release profile", "Coverage"],
  );
  assert.ok(
    jobs.get("module-cycles").steps.some((step) => step.run === "node .github/scripts/check-module-cycles.mjs"),
    "module-cycles does not run check-module-cycles.mjs",
  );
  assert.ok(
    jobs.get("module-cycles").steps.some((step) => step.run === "node .github/scripts/check-crate-responsibilities.mjs"),
    "module-cycles does not run check-crate-responsibilities.mjs",
  );

  for (const [id, each] of jobs) {
    const withoutLto = ['CARGO_PROFILE_RELEASE_LTO="false"', 'CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16"'];
    assert.deepEqual(each.profile, id.startsWith("tauri-build") ? withoutLto : [], `${id}: release profile`);
    if (id === "release-profile") {
      assert.equal(each.jobIf, "github.ref == 'refs/heads/main'");
    } else if (id === "rust") {
      // The required check over the two Rust jobs: skipped, it would pass.
      assert.equal(each.needs, "[rust-lint, rust-tests]");
      assert.equal(each.jobIf, "${{ always() }}");
      assert.deepEqual(each.steps.map((step) => step.hasIf), [false], "the Rust gate is one unconditional step");
      for (const line of [
        "LINT: ${{ needs.rust-lint.result }}",
        "TESTS: ${{ needs.rust-tests.result }}",
        'if [[ "$LINT" != success || "$TESTS" != success ]]; then',
        "exit 1",
      ]) {
        assert.ok(each.lines.includes(line), `the Rust gate lacks: ${line}`);
      }
    } else if (id === "coverage") {
      assert.equal(each.jobIf, "github.event_name != 'pull_request'");
      assert.equal(each.detects, false, "coverage should not run the detect action");
      assert.deepEqual([...each.reads], []);
    } else {
      assert.equal(each.jobIf, null, `${id} is a required job: it takes no job-level if`);
      assert.ok(each.detects, `${id} does not run the detect action`);
      assert.deepEqual([...each.reads], ["code"], `${id} reads ${[...each.reads].join(", ")}`);
    }
  }

  // A documentation-only pull request is the one these two check.
  for (const script of ["check-agent-docs.mjs", "check-adr.mjs"]) {
    const docsStep = jobs.get("supply-chain").steps.find((step) => step.run === `node .github/scripts/${script}`);
    assert.ok(docsStep, `supply-chain must run ${script}`);
    assert.equal(docsStep.hasIf, false, `the supply-chain ${script} step must run unconditionally`);
  }

  // `Release profile` builds every published plugin, the offered ones included.
  const ciLines = readLines(".github/workflows/ci.yml");
  const releaseProfile = ciLines.slice(ciLines.indexOf("  release-profile:"), ciLines.indexOf("  coverage:"));
  assert.ok(
    releaseProfile.some((line) => line.includes("node .github/scripts/plugins-release.mjs packages")),
    "release-profile must build the plugins plugins-release.mjs lists",
  );

  // What users install is built with `[profile.release]` as it is.
  for (const file of [
    ".github/workflows/release.yml",
    ".github/workflows/plugins-release.yml",
    ".github/actions/plugin-packages/action.yml",
  ]) {
    assert.ok(!readLines(file).some((line) => line.includes("CARGO_PROFILE_")), `${file} overrides a build profile`);
  }
  // Nor may a workflow-level or step-level setting reach `Release profile`.
  const inTauriJobs = [...jobs.values()].flatMap((each) => each.profile).length;
  const inWorkflow = readLines(".github/workflows/ci.yml").filter((line) => line.includes("CARGO_PROFILE_RELEASE_"));
  assert.equal(inWorkflow.length, inTauriJobs, "ci.yml sets the release profile outside the Tauri build jobs' env");
});

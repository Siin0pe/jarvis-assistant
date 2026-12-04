import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  formatOutputs,
  JOB_KEYS,
  OUTPUT_KEYS,
  parseArgs,
  requestAllJobs,
  writeOutputs,
} from "./ci-changes.mjs";

const SCRIPT = fileURLToPath(new URL("./ci-changes.mjs", import.meta.url));

const BASE = "a".repeat(40);
const HEAD = "b".repeat(40);

// Expected flags, written in full so that a test never recomputes them.
const NONE = { all: false, rust: false, frontend: false, msrv: false, supplyChain: false, tauriBuild: false, rustLinux: false, rustMacos: false, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };
const EVERY = { all: true, rust: true, frontend: true, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const RUST_MS_TAURI = { all: false, rust: true, frontend: false, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const RUST_FRONTEND_MS_TAURI = { all: false, rust: true, frontend: true, msrv: true, supplyChain: false, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const CARGO = { all: false, rust: true, frontend: false, msrv: true, supplyChain: true, tauriBuild: true, rustLinux: true, rustMacos: true, tauriBuildLinux: true, tauriBuildMacos: true, coverage: true };
const NODE = { all: false, rust: false, frontend: true, msrv: false, supplyChain: true, tauriBuild: true, rustLinux: false, rustMacos: false, tauriBuildLinux: true, tauriBuildMacos: true, coverage: false };
const SUPPLY_CHAIN = { all: false, rust: false, frontend: false, msrv: false, supplyChain: true, tauriBuild: false, rustLinux: false, rustMacos: false, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };
const CLIPPY = { all: false, rust: true, frontend: false, msrv: false, supplyChain: false, tauriBuild: false, rustLinux: true, rustMacos: true, tauriBuildLinux: false, tauriBuildMacos: false, coverage: false };

const GIT_ENV = {
  ...process.env,
  GIT_AUTHOR_NAME: "Jarvis CI",
  GIT_AUTHOR_EMAIL: "ci@example.invalid",
  GIT_COMMITTER_NAME: "Jarvis CI",
  GIT_COMMITTER_EMAIL: "ci@example.invalid",
};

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
  write(directory, "crates/jarvis-protocol/src/lib.rs", "// base\n");
  write(directory, "package.json", "{}\n");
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

function runCli(cwd, args, extra = {}) {
  const env = { ...process.env };
  delete env.GITHUB_OUTPUT;
  const result = spawnSync(process.execPath, [SCRIPT, ...args], {
    cwd,
    encoding: "utf8",
    env: { ...env, ...extra },
  });
  assert.equal(result.error, undefined);
  return result;
}

function outputsOf(stdout) {
  const flags = {};
  for (const line of stdout.split("\n")) {
    if (line.length === 0) {
      continue;
    }
    const [key, value] = line.split("=");
    flags[key] = value === "true";
  }
  return flags;
}

test("requestAllJobs returns the fail-open flags", () => {
  assert.deepEqual(requestAllJobs(), EVERY);
});

test("parses the base and head SHAs", () => {
  assert.deepEqual(parseArgs(["--base", BASE, "--head", HEAD]), {
    mode: "range",
    base: BASE,
    head: HEAD,
    expectHead: null,
    errors: [],
  });
  assert.deepEqual(parseArgs([`--head=${HEAD}`, `--base=${BASE}`]), {
    mode: "range",
    base: BASE,
    head: HEAD,
    expectHead: null,
    errors: [],
  });
});

test("parses the all and pull-request modes", () => {
  assert.deepEqual(parseArgs(["--all"]), {
    mode: "all",
    base: null,
    head: null,
    expectHead: null,
    errors: [],
  });
  assert.deepEqual(parseArgs(["--pull-request"]), {
    mode: "pullRequest",
    base: null,
    head: null,
    expectHead: null,
    errors: [],
  });
  assert.deepEqual(parseArgs(["--pull-request", `--expect-head=${HEAD}`]), {
    mode: "pullRequest",
    base: null,
    head: null,
    expectHead: HEAD,
    errors: [],
  });
});

test("reports every argument problem instead of guessing", () => {
  const cases = [
    [[], /--base is missing/],
    [["--base", BASE], /--head is missing/],
    [["--head", HEAD], /--base is missing/],
    [["--base", BASE, "--head"], /--head needs a commit SHA/],
    [["--base=", "--head", HEAD], /--base needs a commit SHA/],
    [["--base", "main", "--head", HEAD], /--base is not a commit SHA/],
    [["--base", BASE, "--head", "HEAD~1"], /--head is not a commit SHA/],
    [["--base", "--upload-pack=evil", "--head", HEAD], /--base is not a commit SHA/],
    [["--base", BASE, "--base", HEAD, "--head", HEAD], /--base was given more than once/],
    [["--all", "--pull-request"], /--all and --pull-request cannot be combined/],
    [["--all", "--base", BASE], /--base and --head are only valid without/],
    [["--pull-request", "--head", HEAD], /--base and --head are only valid without/],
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
  assert.deepEqual(parseArgs(["--base", "main", "--head", HEAD]).base, null);
});

test("formats the outputs in a stable order", () => {
  assert.equal(formatOutputs(RUST_MS_TAURI), "all=false\nrust=true\nfrontend=false\nmsrv=true\nsupplyChain=false\ntauriBuild=true\nrustLinux=true\nrustMacos=true\ntauriBuildLinux=true\ntauriBuildMacos=true\ncoverage=true\n");
  assert.equal(formatOutputs(requestAllJobs()), "all=true\nrust=true\nfrontend=true\nmsrv=true\nsupplyChain=true\ntauriBuild=true\nrustLinux=true\nrustMacos=true\ntauriBuildLinux=true\ntauriBuildMacos=true\ncoverage=true\n");
});

test("writes the outputs to GITHUB_OUTPUT when the variable is set", (t) => {
  const target = join(temporaryDirectory(t, "jarvis-ci-output-"), "github-output.txt");
  writeFileSync(target, "previous=1\n", "utf8");

  const written = [];
  writeOutputs(requestAllJobs(), {
    env: { GITHUB_OUTPUT: target },
    stdout: { write: (text) => written.push(text) },
  });

  assert.equal(readFileSync(target, "utf8"), "previous=1\nall=true\nrust=true\nfrontend=true\nmsrv=true\nsupplyChain=true\ntauriBuild=true\nrustLinux=true\nrustMacos=true\ntauriBuildLinux=true\ntauriBuildMacos=true\ncoverage=true\n");
  assert.deepEqual(written, []);
});

test("prints key=value lines when GITHUB_OUTPUT is not set", () => {
  for (const env of [{}, { GITHUB_OUTPUT: "" }]) {
    const written = [];
    writeOutputs(NONE, { env, stdout: { write: (text) => written.push(text) } });
    assert.deepEqual(written, ["all=false\nrust=false\nfrontend=false\nmsrv=false\nsupplyChain=false\ntauriBuild=false\nrustLinux=false\nrustMacos=false\ntauriBuildLinux=false\ntauriBuildMacos=false\ncoverage=false\n"]);
  }
});

test("CLI requests no job for a documentation-only pull request", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  const head = repository.commit("docs");

  const result = runCli(repository.directory, ["--base", repository.base, "--head", head]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), NONE);
});

test("CLI requests the jobs of each category", (t) => {
  const cases = [
    { path: "crates/jarvis-core/src/lib.rs", expected: RUST_MS_TAURI },
    { path: "crates/jarvis-protocol/src/lib.rs", expected: RUST_FRONTEND_MS_TAURI },
    { path: "Cargo.toml", expected: CARGO },
    { path: "package.json", expected: NODE },
    { path: "deny.toml", expected: SUPPLY_CHAIN },
    { path: "clippy.toml", expected: CLIPPY },
    { path: ".github/workflows/ci.yml", expected: EVERY },
    { path: "mystery.txt", expected: EVERY },
  ];
  for (const { path, expected } of cases) {
    const repository = createRepository(t);
    repository.write(path, "changed\n");
    repository.git(["add", "--all"]);
    const head = repository.commit(`change ${path}`);

    const result = runCli(repository.directory, ["--base", repository.base, "--head", head]);

    assert.equal(result.status, 0, path);
    assert.deepEqual(outputsOf(result.stdout), expected, path);
  }
});

test("CLI reports the deleted path of a rename out of an unknown location", (t) => {
  const repository = createRepository(t);
  repository.git(["mv", "mystery.txt", "docs/moved.md"]);
  const head = repository.commit("rename");

  const result = runCli(repository.directory, ["--base", repository.base, "--head", head]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /unknown path\(s\): "mystery\.txt"/);
});

test("CLI fails open when a SHA is unknown to the repository", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  const head = repository.commit("docs");

  const result = runCli(repository.directory, ["--base", "c".repeat(40), "--head", head]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /git diff failed/);
});

test("CLI fails open when the diff is empty", (t) => {
  const repository = createRepository(t);

  const result = runCli(repository.directory, ["--base", repository.base, "--head", repository.base]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /no changed path/);
});

test("CLI fails open when an argument is missing or is not a SHA", (t) => {
  const repository = createRepository(t);
  const cases = [
    [[], /--base is missing/],
    [["--base", repository.base], /--head is missing/],
    [["--base", repository.base, "--head", "HEAD"], /--head is not a commit SHA/],
    [["--base", "--upload-pack=evil", "--head", repository.base], /--base is not a commit SHA/],
  ];
  for (const [args, pattern] of cases) {
    const result = runCli(repository.directory, args);
    assert.equal(result.status, 0, JSON.stringify(args));
    assert.deepEqual(outputsOf(result.stdout), EVERY, JSON.stringify(args));
    assert.match(result.stderr, pattern);
  }
});

test("CLI fails open outside a Git repository", (t) => {
  const directory = temporaryDirectory(t, "jarvis-ci-changes-");

  const result = runCli(directory, ["--base", BASE, "--head", HEAD]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /git diff failed/);
});

test("CLI writes the outputs to GITHUB_OUTPUT", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  const head = repository.commit("docs");
  const target = join(repository.directory, "github-output.txt");

  const result = runCli(repository.directory, ["--base", repository.base, "--head", head], { GITHUB_OUTPUT: target });

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "");
  assert.equal(readFileSync(target, "utf8"), "all=false\nrust=false\nfrontend=false\nmsrv=false\nsupplyChain=false\ntauriBuild=false\nrustLinux=false\nrustMacos=false\ntauriBuildLinux=false\ntauriBuildMacos=false\ncoverage=false\n");
});

test("CLI fails loudly when the outputs cannot be written", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  const head = repository.commit("docs");
  const target = join(repository.directory, "missing-directory", "github-output.txt");

  const result = runCli(repository.directory, ["--base", repository.base, "--head", head], { GITHUB_OUTPUT: target });

  assert.equal(result.status, 1);
  assert.deepEqual(outputsOf(result.stdout), NONE);
  assert.match(result.stderr, /cannot write the outputs/);
});

test("CLI --all requests every job without touching Git", (t) => {
  // Not a Git repository: --all must succeed anyway, without a warning.
  const directory = temporaryDirectory(t, "jarvis-ci-changes-");

  const result = runCli(directory, ["--all"]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.doesNotMatch(result.stderr, /warning/);
  assert.match(result.stderr, /requested job\(s\): rust, frontend, msrv, supplyChain, tauriBuild, rustLinux, rustMacos, tauriBuildLinux, tauriBuildMacos, coverage/);
});

test("CLI classifies a pull request from its merge commit", (t) => {
  const repository = createPullRequest(t);
  repository.write("crates/jarvis-core/src/lib.rs", "// changed\n");
  repository.git(["add", "--all"]);
  const head = mergePullRequest(repository, "pr");

  const result = runCli(repository.directory, ["--pull-request", "--expect-head", head]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), RUST_MS_TAURI);
  assert.match(result.stderr, /requested job\(s\): rust, msrv, tauriBuild, rustLinux, rustMacos, tauriBuildLinux, tauriBuildMacos, coverage/);
});

test("CLI fails open when the pull request checkout is stale", (t) => {
  const repository = createPullRequest(t);
  repository.write("crates/jarvis-core/src/lib.rs", "// changed\n");
  repository.git(["add", "--all"]);
  mergePullRequest(repository, "pr");

  const stale = "c".repeat(40);
  const result = runCli(repository.directory, ["--pull-request", "--expect-head", stale]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /was built from/);
  assert.match(result.stderr, new RegExp(stale));
});

test("CLI fails open when HEAD is not a pull request merge commit", (t) => {
  const repository = createRepository(t);
  repository.write("docs/architecture.md", "changed\n");
  repository.git(["add", "--all"]);
  repository.commit("docs");

  const result = runCli(repository.directory, ["--pull-request"]);

  assert.equal(result.status, 0);
  assert.deepEqual(outputsOf(result.stdout), EVERY);
  assert.match(result.stderr, /pull request detection failed/);
});

test("CLI fails open without arguments, on a pull request or not", (t) => {
  const repository = createRepository(t);

  for (const args of [[], ["--base", repository.base]]) {
    const result = runCli(repository.directory, args);
    assert.equal(result.status, 0, JSON.stringify(args));
    assert.deepEqual(outputsOf(result.stdout), EVERY, JSON.stringify(args));
  }
});

test("CLI --all writes the outputs to GITHUB_OUTPUT", (t) => {
  const directory = temporaryDirectory(t, "jarvis-ci-changes-");
  const target = join(directory, "github-output.txt");

  const result = runCli(directory, ["--all"], { GITHUB_OUTPUT: target });

  assert.equal(result.status, 0);
  assert.equal(result.stdout, "");
  assert.equal(readFileSync(target, "utf8"), "all=true\nrust=true\nfrontend=true\nmsrv=true\nsupplyChain=true\ntauriBuild=true\nrustLinux=true\nrustMacos=true\ntauriBuildLinux=true\ntauriBuildMacos=true\ncoverage=true\n");
});

// The workflow reads the detector through the composite action: an output the
// action forgets, or a job reading another job's flag, would silently skip
// business steps. Raw lines are read, not YAML: the files are this repository's.
const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));

function readLines(path) {
  return readFileSync(join(REPOSITORY, path), "utf8").split(/\r?\n/);
}

test("the detect action exposes every output from the detector", () => {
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
  assert.deepEqual(declared, OUTPUT_KEYS);
});

test("each workflow job detects its changes and reads its own flag", () => {
  const camelCase = (id) => id.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
  const jobs = new Map();
  let job = null;
  let inJobs = false;
  for (const line of readLines(".github/workflows/ci.yml")) {
    if (/^\S/.test(line)) {
      inJobs = line === "jobs:";
      job = null;
      continue;
    }
    const id = inJobs ? line.match(/^  ([a-z][a-z-]*):$/) : null;
    if (id) {
      job = { key: camelCase(id[1]), detects: false, reads: new Set() };
      jobs.set(id[1], job);
    } else if (job) {
      if (line.includes("uses: ./.github/actions/detect")) {
        job.detects = true;
      }
      for (const read of line.matchAll(/steps\.changes\.outputs\.([A-Za-z]+)/g)) {
        job.reads.add(read[1]);
      }
    }
  }

  assert.deepEqual([...jobs.values()].map((each) => each.key), JOB_KEYS);
  for (const [id, each] of jobs) {
    assert.ok(each.detects, `${id} does not run the detect action`);
    assert.deepEqual([...each.reads], [each.key], `${id} reads ${[...each.reads].join(", ")}`);
  }
});

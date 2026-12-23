import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { cleanGitEnv } from "./support/git-env.mjs";

const SCRIPT = fileURLToPath(new URL("./install-hooks.mjs", import.meta.url));
const ENV = cleanGitEnv();

function temporaryDirectory(t) {
  const directory = mkdtempSync(join(tmpdir(), "jarvis-install-hooks-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  return directory;
}

test("points a git checkout at the repository's hooks", (t) => {
  const directory = temporaryDirectory(t);
  execFileSync("git", ["init", "--quiet"], { cwd: directory, env: ENV, stdio: ["ignore", "pipe", "pipe"] });

  const result = spawnSync(process.execPath, [SCRIPT], { cwd: directory, env: ENV, encoding: "utf8" });

  assert.equal(result.status, 0, result.stderr);
  assert.equal(
    execFileSync("git", ["config", "--local", "--get", "core.hooksPath"], {
      cwd: directory,
      env: ENV,
      encoding: "utf8",
    }).trim(),
    ".githooks",
  );
});

test("does nothing outside a git checkout, and does not fail", (t) => {
  const directory = temporaryDirectory(t);

  const result = spawnSync(process.execPath, [SCRIPT], { cwd: directory, env: ENV, encoding: "utf8" });

  assert.equal(result.status, 0, result.stderr);
});

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { cleanGitEnv } from "./support/git-env.mjs";

const ROOT_MANIFEST = fileURLToPath(new URL("../../Cargo.toml", import.meta.url));

function workspaceExclude(cargoToml) {
  const section = cargoToml.match(/^\[workspace\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m);
  assert.ok(section !== null, "Cargo.toml: missing [workspace] section");
  const body = section[1].replace(/#[^\n]*/g, "");
  const list = body.match(/^\s*exclude\s*=\s*\[([\s\S]*?)\]/m)?.[1];
  assert.ok(list !== undefined, "Cargo.toml: missing exclude list in [workspace]");
  const entries = [...list.matchAll(/"([^"]*)"|'([^']*)'/g)].map((match) => match[1] ?? match[2]);
  assert.ok(entries.length > 0, "Cargo.toml: empty exclude list in [workspace]");
  return entries;
}

function writeFiles(root, files) {
  for (const [relative, content] of Object.entries(files)) {
    const target = join(root, relative);
    mkdirSync(join(target, ".."), { recursive: true });
    writeFileSync(target, content, "utf8");
  }
}

function runFmtInNestedWorktree(t, exclude) {
  const root = mkdtempSync(join(tmpdir(), "jarvis-nested-worktree-"));
  const worktree = join(root, ".claude", "worktrees", "nested");
  const env = cleanGitEnv();
  t.after(() => {
    spawnSync("git", ["worktree", "remove", "--force", worktree], { cwd: root, env, stdio: "ignore" });
    rmSync(root, { recursive: true, force: true, maxRetries: 3 });
  });

  writeFiles(root, {
    "Cargo.toml": [
      "[workspace]",
      'resolver = "3"',
      'members = ["crates/app"]',
      `exclude = ${JSON.stringify(exclude)}`,
      "",
      "[workspace.dependencies]",
      'dep = { path = "vendor/dep" }',
      "",
    ].join("\n"),
    "crates/app/Cargo.toml": [
      "[package]",
      'name = "app"',
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "[dependencies]",
      "dep = { workspace = true }",
      "",
    ].join("\n"),
    "crates/app/src/lib.rs": "pub fn answer() -> u8 {\n    dep::one()\n}\n",
    "vendor/dep/Cargo.toml": [
      "[package]",
      'name = "dep"',
      'version = "0.1.0"',
      'edition = "2024"',
      "",
    ].join("\n"),
    "vendor/dep/src/lib.rs": "pub fn one() -> u8 {\n    1\n}\n",
  });

  const git = (args) => execFileSync("git", args, { cwd: root, env, stdio: ["ignore", "pipe", "pipe"] });
  git(["init", "--quiet"]);
  git(["add", "."]);
  git([
    "-c",
    "user.name=Test",
    "-c",
    "user.email=test@example.invalid",
    "-c",
    "commit.gpgsign=false",
    "commit",
    "--quiet",
    "-m",
    "init",
  ]);
  git(["worktree", "add", "--quiet", ".claude/worktrees/nested", "-b", "wt"]);

  return spawnSync("cargo", ["fmt", "--all", "--", "--check"], {
    cwd: worktree,
    env,
    encoding: "utf8",
  });
}

test("cargo fmt --all passes in a worktree under .claude/worktrees with the root Cargo.toml exclude", (t) => {
  const exclude = workspaceExclude(readFileSync(ROOT_MANIFEST, "utf8"));
  const result = runFmtInNestedWorktree(t, exclude);
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
});

test("without .claude in exclude, cargo fmt --all reproduces the nested-worktree workspace error", (t) => {
  const result = runFmtInNestedWorktree(t, ["vendor"]);
  assert.equal(result.error, undefined, result.error?.message);
  assert.notEqual(result.status, 0, "expected cargo fmt --all to fail without .claude excluded");
  assert.match(result.stderr, /believes it's in a workspace when it's not/);
});

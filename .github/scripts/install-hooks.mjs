// Points git at the repository's hooks (`.githooks/`), so `git push` runs
// the whole local CI first (`local-ci.mjs`). Run by `npm install` (the root
// `prepare` script); outside a git checkout (a source archive) it does
// nothing.

import { spawnSync } from "node:child_process";

const inside = spawnSync("git", ["rev-parse", "--is-inside-work-tree"], { encoding: "utf8" });
if (inside.status === 0 && inside.stdout.trim() === "true") {
  const set = spawnSync("git", ["config", "core.hooksPath", ".githooks"], { stdio: "inherit" });
  process.exitCode = set.status ?? 1;
}

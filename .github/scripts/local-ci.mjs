// The whole local CI of AGENTS.md (« Commands »), in its order: every step
// must pass with zero warnings before a push. The `pre-push` hook of
// `.githooks/` runs it (installed by `npm install`, see
// `install-hooks.mjs`); run it by hand with `node .github/scripts/local-ci.mjs`.
// A missing tool fails the run with how to install it: a step is never
// skipped (AGENTS.md, « Checks are never bypassed »).

import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** Clippy and rustdoc deny every warning, as CI does. */
const DENY_WARNINGS = { RUSTFLAGS: "-D warnings", RUSTDOCFLAGS: "-D warnings" };

/** The steps, each a command and what installs its tool when it is missing. */
export const STEPS = [
  { name: "format", cmd: ["cargo", "fmt", "--all", "--", "--check"] },
  { name: "clippy", cmd: ["cargo", "clippy", "--workspace", "--all-targets", "--all-features"], env: DENY_WARNINGS },
  {
    name: "tests",
    cmd: ["cargo", "nextest", "run", "--workspace", "--all-features"],
    install: "cargo install cargo-nextest --locked",
  },
  { name: "doctests", cmd: ["cargo", "test", "--doc", "--workspace", "--all-features"] },
  { name: "docs", cmd: ["cargo", "doc", "--workspace", "--no-deps", "--all-features"], env: DENY_WARNINGS },
  { name: "generated bindings unchanged", cmd: ["node", ".github/scripts/check-generated-bindings.mjs"] },
  { name: "HUD check", cmd: ["npm", "run", "check"] },
  { name: "HUD tests", cmd: ["npm", "test", "-w", "jarvis-shell"] },
  { name: "HUD capture bench list", cmd: ["node", "--test", "crates/jarvis-shell/bench/list.test.mjs"] },
  { name: "script tests", cmd: ["node", "--test", ".github/scripts/**/*.test.mjs"] },
  {
    name: "module cycles",
    cmd: ["node", ".github/scripts/check-module-cycles.mjs"],
    install: "cargo install cargo-modules@0.28.0 --locked",
  },
  { name: "file length", cmd: ["node", ".github/scripts/check-file-length.mjs"] },
  { name: "Tauri versions", cmd: ["node", ".github/scripts/check-tauri-versions.mjs"] },
  { name: "pre-releases", cmd: ["node", ".github/scripts/check-prereleases.mjs"] },
  {
    name: "unused dependencies and features",
    cmd: ["node", ".github/scripts/check-dependencies.mjs"],
    install: "cargo install cargo-machete@0.10.1 --locked && cargo install cargo-hack@0.6.48 --locked",
  },
  {
    name: "dependencies",
    cmd: [
      "cargo", "deny", "--all-features", "check",
      "-D", "advisory-not-detected", "-D", "license-exception-not-encountered",
      "-D", "unmatched-skip", "-D", "unnecessary-skip",
    ],
    install: "cargo install cargo-deny --locked",
  },
];

function run({ name, cmd, env, install }) {
  console.log(`\n== ${name}: ${cmd.join(" ")}`);
  const [program, ...args] = cmd;
  const result = spawnSync(program, args, {
    stdio: "inherit",
    env: { ...process.env, ...env },
    // `npm` and `cargo` subcommands are `.cmd` shims or need PATHEXT on Windows.
    shell: process.platform === "win32",
  });
  if (result.status === 0) return true;
  console.error(`\n✗ ${name} failed${install ? ` (its tool missing? ${install})` : ""}`);
  return false;
}

function main() {
  for (const step of STEPS) {
    if (!run(step)) process.exit(1);
  }
  console.log("\n✓ local CI passed");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main();
}

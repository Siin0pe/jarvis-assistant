// The whole local CI of AGENTS.md ("Commands"), in its order: every step
// must pass with zero warnings before a push. The `pre-push` hook of
// `.githooks/` runs it (installed by `npm install`, see
// `install-hooks.mjs`); run it by hand with `node .github/scripts/local-ci.mjs`.
// It also runs every script check and script test of the CI workflow, so a
// check the CI runs is not left to GitHub alone (AGENTS.md, "Checks are
// never bypassed"); `local-ci.test.mjs` fails on one it lacks.
// A missing tool fails the run with how to install it: a step is never
// skipped.

import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { MODULES_VERSION } from "./module-graph.mjs";

/** Clippy and rustdoc deny every warning, as CI does. */
const DENY_WARNINGS = { RUSTFLAGS: "-D warnings", RUSTDOCFLAGS: "-D warnings" };

/** Nextest filter of the voice model tests that run in CI and locally. */
export const VOICE_MODEL_FILTER =
  "package(jarvis-voice) and not binary(stt_model) and not binary(short_words_model) and not binary(pocket_model) and not binary(wake_transcript_model)";

/** The steps, each a command and what installs its tool when it is missing. */
export const STEPS = [
  { name: "format", cmd: ["cargo", "fmt", "--all", "--", "--check"] },
  { name: "clippy", cmd: ["cargo", "clippy", "--workspace", "--all-targets", "--all-features"], env: DENY_WARNINGS },
  {
    name: "tests",
    cmd: ["cargo", "nextest", "run", "--workspace", "--all-features"],
    install: "cargo install cargo-nextest --locked",
  },
  {
    name: "voice model tests",
    cmd: [
      "cargo", "nextest", "run", "--workspace", "--all-features",
      "--run-ignored", "only", "-E", VOICE_MODEL_FILTER,
    ],
    install: "node .github/scripts/sherpa-onnx.mjs <folder>",
  },
  { name: "doctests", cmd: ["cargo", "test", "--doc", "--workspace", "--all-features"] },
  { name: "docs", cmd: ["cargo", "doc", "--workspace", "--no-deps", "--all-features"], env: DENY_WARNINGS },
  { name: "generated bindings unchanged", cmd: ["node", ".github/scripts/check-generated-bindings.mjs"] },
  { name: "HUD check", cmd: ["npm", "run", "check"] },
  { name: "HUD lint", cmd: ["npm", "run", "lint", "-w", "jarvis-shell"] },
  { name: "HUD tests", cmd: ["npm", "test", "-w", "jarvis-shell"] },
  { name: "HUD capture bench list", cmd: ["npm", "run", "test:bench", "-w", "jarvis-shell"] },
  { name: "HUD build", cmd: ["npm", "run", "build"] },
  { name: "script tests", cmd: ["node", "--test", ".github/scripts/**/*.test.mjs"] },
  { name: "i18n catalogues", cmd: ["node", ".github/scripts/check-i18n.mjs"] },
  { name: "core names", cmd: ["node", ".github/scripts/check-core-names.mjs"] },
  { name: "word lists", cmd: ["node", ".github/scripts/check-word-lists.mjs"] },
  {
    name: "module cycles",
    cmd: ["node", ".github/scripts/check-module-cycles.mjs"],
    install: `cargo install cargo-modules@${MODULES_VERSION} --locked`,
  },
  {
    name: "crate responsibilities",
    cmd: ["node", ".github/scripts/check-crate-responsibilities.mjs"],
    install: `cargo install cargo-modules@${MODULES_VERSION} --locked`,
  },
  { name: "crate graph", cmd: ["node", ".github/scripts/check-crate-graph.mjs"] },
  { name: "file length", cmd: ["node", ".github/scripts/check-file-length.mjs"] },
  { name: "agent files", cmd: ["node", ".github/scripts/check-agent-docs.mjs"] },
  { name: "decision records", cmd: ["node", ".github/scripts/check-adr.mjs"] },
  {
    name: "British spelling",
    cmd: ["node", ".github/scripts/check-spelling.mjs"],
    install: "python -m pip install --require-hashes -r .github/scripts/check-spelling/requirements.txt",
  },
  { name: "Tauri versions", cmd: ["node", ".github/scripts/check-tauri-versions.mjs"] },
  { name: "app version", cmd: ["node", ".github/scripts/check-release-version.mjs"] },
  { name: "pre-releases", cmd: ["node", ".github/scripts/check-prereleases.mjs"] },
  {
    name: "unused dependencies",
    cmd: ["node", ".github/scripts/check-unused-dependencies.mjs"],
    install: "cargo install cargo-machete@0.10.1 --locked",
  },
  {
    name: "features",
    cmd: ["node", ".github/scripts/check-features.mjs"],
    install: "cargo install cargo-hack@0.6.48 --locked",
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

/**
 * The script checks and script tests a workflow runs (`run: node
 * .github/scripts/check-….mjs` and `run: node --test …`), each as the command
 * a step's `cmd` holds.
 */
export function ciChecks(workflow) {
  const commands = [];
  for (const [, line] of workflow.matchAll(/^\s*(?:- )?run: (node (?:--test |\.github\/scripts\/check-).*)$/gm)) {
    commands.push(line.trim().split(/\s+/).map((word) => word.replace(/^"(.*)"$/, "$1")));
  }
  return commands;
}

/** The `-E` filter expressions of the `--run-ignored only` nextest steps in `workflow`. */
export function voiceModelFilters(workflow) {
  const filters = [];
  for (const [, , filter] of workflow.matchAll(
    /^\s*(?:- )?run:\s+cargo nextest run\b[^\n]*--run-ignored\s+only\s+-E\s+(['"])([^'"]+)\1\s*$/gm,
  )) {
    filters.push(filter);
  }
  return filters;
}

/** The commands of `commands` that no step of `steps` runs. */
export function missingSteps(commands, steps) {
  const runs = new Set(steps.map(({ cmd }) => cmd.join(" ")));
  return commands.filter((command) => !runs.has(command.join(" ")));
}

/**
 * On Windows, only `npm` is a `.cmd` shim (Node refuses to spawn `.cmd`
 * without a shell). `cargo` and `node` are executables: spawning them directly
 * keeps arguments with spaces and parentheses (such as nextest's `-E` filter)
 * intact instead of passing them unquoted through `cmd.exe`.
 */
export function needsShell(program, platform = process.platform) {
  return platform === "win32" && program === "npm";
}

function run({ name, cmd, env, install }) {
  console.log(`\n== ${name}: ${cmd.join(" ")}`);
  const [program, ...args] = cmd;
  const result = spawnSync(program, args, {
    stdio: "inherit",
    env: { ...process.env, ...env },
    shell: needsShell(program),
  });
  if (result.status === 0) return true;
  console.error(`\n✗ ${name} failed${install ? ` (missing tool or setup? ${install})` : ""}`);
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

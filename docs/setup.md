# Setup

## Requirements

| Tool | Version | Why |
|---|---|---|
| Windows | 10 (1803+) or 11, x64 | Reference platform ([ADR-0014](decisions/ADR-0014-windows-linux-macos.md)); the setup below is the Windows one |
| Linux | x86_64, glibc distributions | Port in progress (JAR-39): needs `webkit2gtk-4.1` and friends ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)), plus `pkg-config` and `libdbus-1-dev` for the Secret Service store |
| macOS | aarch64 (Apple silicon) | Port in progress (JAR-39): needs the Xcode command line tools ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)) |
| WebView2 (Windows) | Preinstalled on these versions | Tauri's webview |
| Microsoft C++ Build Tools (Windows) | "Desktop development with C++" workload | Required by Tauri ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)) |
| Rust | Stable via rustup, **1.92 or newer**; on Windows the MSVC toolchain (`rustup default stable-msvc`) | MSRV set by Tauri 2.13. `rust-toolchain.toml` installs rustfmt and clippy |
| Node.js | 20.19+ or 22.12+, LTS recommended; CI uses the exact version in `.node-version` | Required by Vite 8 ([Vite guide](https://vite.dev/guide/)). Enforced by `engines` in `package.json` |
| npm | Comes with Node.js | npm workspaces |

Version rules are in [ADR-0008](decisions/ADR-0008-dependency-version-policy.md), with Tauri version alignment clarified by [ADR-0011](decisions/ADR-0011-tauri-version-alignment.md).

## Commands

Run from the repository root.

| Goal | Command |
|---|---|
| Install frontend dependencies | `npm install` |
| Build the Rust workspace | `cargo build` |
| Run the HUD in dev mode | `npm run tauri dev` |
| Build the frontend only | `npm run build` |
| Format Rust code | `cargo fmt --all` |
| Lint Rust code | `cargo clippy --workspace --all-targets --all-features` |
| Run Rust tests (and regenerate the TypeScript bindings) | `cargo nextest run --workspace --all-features` ([cargo-nextest](https://nexte.st/), 0.9.131 or later; install it with `cargo install cargo-nextest --locked`) |
| Run Rust doctests | `cargo test --doc --workspace --all-features` |
| Build Rust docs | `cargo doc --workspace --no-deps --all-features` |
| Type-check the frontend | `npm run check` (svelte-check) |
| Audit npm dependencies | `npm audit` |
| Measure code coverage and open the HTML report (optional) | `cargo llvm-cov nextest --workspace --all-features --open` |
| Run mutation tests on one crate (slow; needs [cargo-mutants](https://mutants.rs/installation.html)) | `cargo mutants -p <crate>` |

Code coverage needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) (`cargo install cargo-llvm-cov --locked`) and the `llvm-tools-preview` component (`rustup component add llvm-tools-preview`; cargo-llvm-cov offers to install it). On Windows it works with the MSVC toolchain, not with `x86_64-pc-windows-gnu` (cargo-llvm-cov README, « Platform Support »). Doctests are not measured: that needs nightly. Coverage is informative: there is no threshold.

Before pushing, run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features`, `cargo nextest run --workspace --all-features`, `cargo test --doc --workspace --all-features` and `npm run check`. `--all-features` matters: without it, the tests of the protocol mocks (`mock` feature) do not run, and `cargo doc` reports the links to the `mock` module as broken. They must pass with zero warnings. CI enforces the same checks (JAR-3).

nextest runs each test in its own process. `.config/nextest.toml` kills a test after 30 s and runs a failed test once more: a test that passes on that second try is reported as flaky (`FLKY-FL`) and still fails the run, as a failure to fix. Plain `cargo test --workspace --all-features` still works but has no time limit.

The tests (`cargo nextest run` or `cargo test`) also regenerate the TypeScript bindings of the protocol and the HUD's JSON fixtures ([ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md)). Commit the regenerated files with the Rust change.

## Continuous integration

The `CI` workflow in `.github/workflows/ci.yml` runs on every pull request to `main`, every push to `main`, and manually with `workflow_dispatch`. Five independent jobs on `windows-latest` are the required checks:

| Job | Checks |
|---|---|
| Rust | Formatting, unused workspace dependencies, Clippy with warnings denied, tests (cargo-nextest), doctests, documentation and generated protocol files |
| Frontend | `npm ci`, `npm run check` and `npm run build` |
| MSRV | `cargo +1.92 check --workspace --all-targets --all-features --locked` |
| Supply chain | Tauri version alignment and cargo-deny advisories, licenses, bans and sources |
| Tauri build | `npm run tauri build`, including the NSIS bundle |

The workflow pins Node through `.node-version` and third-party actions through full commit SHAs. Rust caches serve the Rust, MSRV and Tauri build jobs and are saved only on `main`; the Supply chain job has no Cargo cache, and the npm cache stays enabled on the Frontend and Tauri build jobs only. The tests run with cargo-nextest (installed by `taiki-e/install-action` at a pinned version), which does not run doctests, so a separate `cargo test --doc` step runs them. The generated-file check fails on both modified and untracked files; run `cargo nextest run --workspace --all-features` and commit the result if it fails. The unused workspace dependency check appends `[workspace.lints.cargo] unused_workspace_dependencies = "deny"` to `Cargo.toml` for one `cargo fetch --locked --target x86_64-pc-windows-msvc`, then restores the file: Rust 1.92 does not know that table, so it is not committed.

The Linux and macOS jobs (`Rust (Linux)`, `Rust (macOS)`, `Tauri build (Linux)`, `Tauri build (macOS)`) run Clippy, the tests and the documentation on `ubuntu-latest` and `macos-latest` (formatting is checked once, by the Windows job) and build a development package per system (deb, dmg), published as workflow artifacts; a missing package fails the job. These packages are unsigned and for development only. They are **non-blocking** (`continue-on-error`) until the port is stable (JAR-39, [ADR-0014](decisions/ADR-0014-windows-linux-macos.md)); they are then promoted to required checks, together with the ruleset and branch protection.

The `Coverage` job (JAR-57) runs the tests under [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) on `ubuntu-latest`, where the tool is best supported and the runner is the fastest; the few Windows-only modules are therefore not measured, nor are the doctests (cargo-llvm-cov needs nightly for them). It writes the total line coverage and the per-file table in the run's summary (the « Summary » page of the run, linked from the pull request's checks) and uploads the HTML report and `lcov.info` as the `coverage` artifact. It is **informative only**: no threshold, `continue-on-error`, never a required check. A percentage does not tell whether the tests check the right values; it shows which lines no test runs, to guide reviews. It runs the tests with nextest (`cargo llvm-cov nextest`), as the Rust jobs do.

Each job starts by running the change detector `.github/scripts/ci-changes.mjs` (through the composite action `.github/actions/detect`; tested with `node --test .github/scripts/ci-changes.test.mjs .github/scripts/ci-changes/classify.test.mjs .github/scripts/ci-changes/git.test.mjs`), which decides which business steps the change needs. On a pull request it classifies the paths of the merge commit that `actions/checkout` leaves at HEAD; on a push to `main` and on `workflow_dispatch` it requests every job. Business steps are skipped by an `if` on the detector's output, but the job names — and therefore the five required checks on `main` — never change. The detector is fail-open: a Git error, an empty diff or an unknown path requests every job, and a failure to write its output fails the step instead of running with every business step skipped.

The `Mutants` workflow in `.github/workflows/mutants.yml` runs [cargo-mutants](https://mutants.rs/) 27.1.0 every Monday at 03:00 UTC and manually with `workflow_dispatch`. It is not a check of pull requests, so it never blocks one. cargo-mutants changes one function at a time (returns a default value, flips a comparison, deletes a statement) and runs the mutated package's tests: a mutant that no test catches is reported as *missed*, and points at a test that only checks a value's presence, or at code no test runs. The workflow splits the mutants into 8 shards on `windows-latest`: Jarvis targets Windows first, and code behind `#[cfg(windows)]` is not compiled on another system, so its mutants would be reported as missed there. Each shard runs the baseline tests first, then each mutant with cargo-mutants' default timeout (5 times the baseline test time, 20 s at least); a shard fails only when its run breaks (failing baseline, usage or internal error). The `Mutants report` job merges the shards' `missed`, `timeout`, `caught` and `unviable` lists into the `mutants-report` artifact and the run summary, and fails when a mutant was missed. A timeout is not a failure: the mutant changed the behavior enough to hang a test, and the timeout stopped it. Each shard's full `mutants.out` (diffs and logs) is the `mutants-shard-N` artifact. Settings and exclusions are in `.cargo/mutants.toml`, every exclusion with its reason: a missed mutant gets a test, or an exclusion when no test can catch it. Tests run with `cargo test`, because nextest does not run the doctests. Locally, `cargo mutants -p <crate>` reads the same file and writes `mutants.out/` (ignored by Git); `cargo mutants --list` previews the mutants.

The dependency policy is in `deny.toml`. Tauri version alignment is defined by [ADR-0011](decisions/ADR-0011-tauri-version-alignment.md) and checked by `.github/scripts/check-tauri-versions.mjs`; run its tests with `node --test .github/scripts/check-tauri-versions.test.mjs`.

Dependency updates are proposed by Renovate ([ADR-0019](decisions/ADR-0019-renovate-dependency-updates.md)), configured in `.github/renovate.json`: one pull request per update for Cargo, npm and the GitHub Actions (SHA and version comment updated together), one `tauri` pull request for the Tauri crates and npm packages, and a weekly lockfile maintenance pull request. npm ranges are raised with each update (`^2` becomes `^2.13.0`), and TypeScript stays below 7 (ADR-0008). Renovate proposes stable releases only and merges nothing: review and merge its pull requests like any other once the required checks pass. Its "Dependency Dashboard" issue lists the pending updates. Renovate runs through the Mend Renovate GitHub App, which a repository owner installs once (`https://github.com/apps/renovate`, only this repository). To check a configuration change locally: `npx --package renovate -- renovate-config-validator --strict` (it finds `.github/renovate.json`).

## Code conventions

- Dependencies and lints are declared once in the root `Cargo.toml`. Each crate inherits them with `workspace = true`.
- Clippy `all` and `pedantic` are on. `unwrap()`, `expect()`, `dbg!` and `print*!` are warned outside tests.
- Every `#[allow]` carries a `reason = "..."`.
- Every public item is documented (`missing_docs`). Public functions returning `Result` or able to panic have `# Errors` / `# Panics` sections (clippy `missing_errors_doc`, `missing_panics_doc`).
- Errors: `thiserror` in libraries, `anyhow` in binaries. Logging through `tracing`.
- Line endings are LF everywhere (`.gitattributes`).

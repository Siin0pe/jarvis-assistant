# ADR-0150: Lighter CI — parallel module cycles, binary change detector, coverage off PRs, 800-line limit

- Status: Accepted; its cache cleanup superseded by [ADR-0152](ADR-0152-three-ci-checks-removed.md)
- Date: 2026-12-25
- Tickets: JAR-608
- Supersedes: the 500-line file-length limit of [ADR-0041](ADR-0041-checks-never-bypassed.md) (point 2). Its other checks and the rule that checks are never bypassed stay.

## Context

Pull-request CI runs took 23 to 34 minutes in the `Rust` job alone (runs `51782858966`, `51781495235`, `51779191244`: `Rust` 1,374 to 2,058 s, including 260 to 411 s in `check-module-cycles.mjs`; `Coverage` 525 to 698 s; `Tauri build` 1,010 to 1,179 s).

An audit on 24 December 2026 identified five low-value bottlenecks (points 13 to 17), and the maintainer agreed to apply them all (« L'audit tu peux tout faire », recorded in JAR-608). Point 13 (`check-crate-responsibilities.mjs`) waits on open pull requests touching its map; points 14 to 17 are independent and can ship immediately.

## Decision

1. **Remove `check-parent-imports.mjs`, keep the rule in prose, and move `check-module-cycles.mjs` to a parallel required job `Module cycles` (point 14).**
   - `check-parent-imports.mjs` has not failed a CI run since the violations present when it was written were fixed. No other check sees such an import when the parent calls the child by its path, so review holds it: the design rule (« A child imports nothing of its parent but the type its own `impl` blocks extend ») remains in [docs/rules/code.md](../rules/code.md).
   - `check-module-cycles.mjs` moves out of `Rust` into its own `windows-latest` job (`module-cycles`, display name `Module cycles`) with its own `Swatinem/rust-cache` entry and `sherpa-onnx` preparation, so it runs in parallel with `Rust`. `Module cycles` becomes an eighth required check on `main` once merged, while the names of the seven existing required checks remain unchanged.
   - `Rust` and `Rust (Linux)` keep `cargo-modules` installed while `check-crate-responsibilities.mjs` still runs there.
2. **Simplify the change detector `.github/scripts/ci-changes.mjs` to a single `code` flag (point 15).**
   - One script and one composite-action output (`code`), replacing the per-job routing tables.
   - A pull request that changes only documentation (`README.md`, `LICENSE`, `.github/pull_request_template.md`, `.github/renovate.json`, `docs/**`) or agent files (`AGENTS.md`, `CLAUDE.md` anywhere) outputs `code=false`; any other path, rename out of code/unknown into docs (`--no-renames`), empty diff, stale checkout (`--expect-head`), Git error or invalid argument fails open with `code=true`. `push` to `main` and `workflow_dispatch` always output `code=true`.
   - `Supply chain` runs `check-agent-docs.mjs` unconditionally (without `if`), so documentation-only pull requests still validate rule files without installing Rust or `cargo-deny`.
3. **Run `Coverage` outside pull requests only (point 16).**
   - The `coverage` job runs with `if: github.event_name != 'pull_request'` (pushes to `main` and manual `workflow_dispatch` runs), without running the change detector. Coverage was already informative only (`continue-on-error: true`, never required); skipping it on pull requests saves 9 to 12 minutes of runner time per push.
4. **Raise the source file-length limit from 500 to 800 lines (point 17).**
   - `MAX_LINES` in `.github/scripts/check-file-length.mjs` becomes 800, superseding the 500-line figure of [ADR-0041](ADR-0041-checks-never-bypassed.md). The check, its `ALLOWED` stale-entry rule, and the guideline to split files that mix domains remain unchanged.

## Consequences

- `Rust` sheds 4 to 7 minutes of serial `cargo-modules` analysis on every code pull request.
- `Module cycles` adds one Windows Rust cache family (`v0-rust-module-cycles-windows-…`), cleaned up automatically by `.github/workflows/cache-cleanup.yml` after each push to `main`; its size is measured after the first run on `main`.
- After this change merges to `main`, `Module cycles` must be added to the repository's required checks; open pull requests then need `main` merged in to report it.
- Changing any code file runs all code jobs rather than a subset; the detector is much smaller and easier to verify.
- Pull requests no longer produce a coverage artifact; coverage remains available on every push to `main` and on manual workflow runs.
- Files between 501 and 800 lines no longer require artificial splits solely to satisfy the length check.

## Sources

- [ADR-0041](ADR-0041-checks-never-bypassed.md) (checks never bypassed, former 500-line limit).
- [ADR-0075](ADR-0075-agent-files-by-zone.md) (`check-agent-docs.mjs`).
- GitHub Actions pull request runs `51782858966`, `51781495235`, `51779191244`.

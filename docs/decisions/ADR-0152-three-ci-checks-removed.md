# ADR-0152: The MSRV job, the OS-less check and the cache cleanup are removed

- Status: Accepted
- Date: 2026-12-25
- Tickets: JAR-619 (point 18)
- Supersedes: the MSRV check in CI of [ADR-0008](ADR-0008-dependency-version-policy.md), [ADR-0019](ADR-0019-renovate-dependency-updates.md) and [ADR-0021](ADR-0021-quieter-renovate.md); the cache cleanup of [ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md) (point 2) and [ADR-0150](ADR-0150-lighter-ci.md); the automated check of system `cfg`s in [ADR-0074](ADR-0074-checks-the-refactor-did-by-hand.md). Their other decisions stay.

## Context

The audit of 24 December 2026 listed small CI checks that cost more than they catch (point 18), and the maintainer agreed to apply it (« L'audit tu peux tout faire », recorded in JAR-619).

- The `MSRV` job compiles the whole workspace once more, with its own Rust cache (577 MB of GitHub's 10 GB, measured on 25 December 2026). Users get a compiled program ([ADR-0008](ADR-0008-dependency-version-policy.md)), so only those who build Jarvis meet the minimum.
- `check-os-less.mjs` has not failed a CI run.
- The `Cache cleanup` workflow does by hand what GitHub does: past the limit, it [deletes the caches by last access date, oldest first](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#usage-limits-and-eviction-policy).

## Decision

1. **Remove the `MSRV` job and keep `rust-version = "1.101"`**: the declared minimum, which CI no longer checks. Raising it stays a deliberate change (ADR-0008). `renovate.json` holds no version for Rust today (ADR-0021, point 6), and no check now says when a hold is needed. No toolchain is pinned in `rust-toolchain.toml`.
2. **Remove `check-os-less.mjs` and keep the rule** ([docs/rules/code.md](../rules/code.md), « Code rules », [ADR-0014](ADR-0014-windows-linux-macos.md)): review holds it.
3. **Remove the `Cache cleanup` workflow** and leave the eviction to GitHub.
4. **Keep `check-tauri-versions.mjs`**: `tauri build` does not replace it here. The CLI 2.13.0 compares the npm packages it finds among the [first-level dependencies](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.0/crates/tauri-cli/src/helpers/npm.rs), where this npm workspace lists none of `@tauri-apps/*` (they sit under `jarvis-shell`), so its comparison passes on nothing.

## Consequences

- Each code pull request runs one Windows job less, and `main` keeps one cache family less.
- A dependency update that needs a newer Rust than `rust-version`, or code that uses a newer language feature, can merge unnoticed.
- A system `cfg` in business code, or a Windows-only one that clippy on Linux never compiles, is seen by review only.
- A superseded cache entry stays until GitHub evicts it. After a manifest change, two sets of caches can pass 10 GB: at worst one cold build.
- `MSRV` must be removed from the required checks of `main` when this merges, or the pull request stays waiting for it.

## Sources

- [GitHub Actions, dependency caching: usage limits and eviction policy](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#usage-limits-and-eviction-policy).
- [tauri-cli 2.13.0, `helpers/npm.rs`](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.0/crates/tauri-cli/src/helpers/npm.rs).
- [ADR-0150](ADR-0150-lighter-ci.md) (the same way of removing a check).

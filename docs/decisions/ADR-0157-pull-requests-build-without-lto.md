# ADR-0157: Pull requests build the application without LTO

- Status: Accepted
- Date: 2026-12-26
- Tickets: JAR-643

## Context

The Windows `Tauri build` job compiles the shipped plugins, the application and the plugin packages with `[profile.release]` (`lto = true`, `codegen-units = 1`, `opt-level = 3`). It is the second longest job: in run `51876595845` (a push to `main`), building the plugins took 5 min 10 and building the application 14 min 23.

On 25 December 2026 the maintainer agreed, as « Checks are never bypassed » asks, to compile without LTO and with more codegen units, **on pull requests only**, by environment variables. The agreement covers nothing else.

## Decision

1. A step of the `Tauri build` job that runs on pull requests only sets `CARGO_PROFILE_RELEASE_LTO=false` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16` (Cargo's [release default](https://doc.rust-lang.org/cargo/reference/profiles.html#release), and the value `voice-samples.yml` uses). Every step of the job still runs.
2. Pushes to `main`, manual runs and `release.yml` set neither variable and keep `[profile.release]`.
3. The step comes after the cache step: `rust-cache` [hashes the `CARGO*` variables](https://github.com/Swatinem/rust-cache/blob/d1527c8f67ef9af357290475d4af4b0fab8f12e0/src/config.ts#L111) into its key, and pull requests save no cache, so a key with these variables would never be found.
4. Windows only: `Tauri build (Linux)` keeps the final compilation on pull requests.
5. The setting stays only if two pull-request runs with it both beat the runs without it.

## Consequences

- A pull request no longer checks the Windows application compiled with the exact settings of the published one: an error of the final compilation alone (LTO, one codegen unit) shows on `main` after the merge, or at the release.
- The compiled dependencies of `main`'s cache do not match the pull request's profile, which is part of [cargo's fingerprint](https://doc.rust-lang.org/nightly/nightly-rustc/cargo/compiler/fingerprint/index.html): a pull request reuses the downloads and compiles the dependencies again.

## Sources

- [Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html).
- `Swatinem/rust-cache`, `src/config.ts` at the pinned commit.

# ADR-0164: Unused dependencies, features and duplicate versions are checked

- Status: Accepted
- Date: 2026-12-26
- Tickets: JAR-273

## Context

AGENTS.md asks that a dependency whose last use moved out be removed and that a crate declare only what it uses, and this was checked by hand. Cargo's `unused_workspace_dependencies` sees a `[workspace.dependencies]` entry that no crate inherits, not a dependency that no source of a crate names. A workspace build unifies features, so a feature that no longer builds alone goes unseen. `cargo deny check bans` only warned about a crate locked in two versions.

The maintainer agreed on 26 December 2026 to block duplicate versions, with the `skip` entries that the duplicates already on `main` need.

## Decision

1. **Unused dependencies fail**: `check-unused-dependencies.mjs` runs cargo-machete 0.10.1. No exception is allowed: the script refuses a `cargo-machete` metadata table, because the tool reports a stale `ignored` entry only when it also finds an unused dependency. It also fails on a manifest the tool could not read, which the tool only prints.
2. **Each feature builds alone**: `check-features.mjs` runs `cargo hack check --each-feature` (cargo-hack 0.6.48) on every workspace crate that declares a feature, without then with `--all-targets`, with warnings denied. It runs on Linux only: no feature is for one system.
3. **A crate locked twice fails**: `deny.toml`'s `[bans]` denies `multiple-versions`, with one `skip` per older series (`aes:=0.8`), so a new series fails and a patch release passes. `unmatched-skip` and `unnecessary-skip` are denied, so an entry goes when it stops applying.
4. **The entries of `skip` present when this ADR is accepted are covered by the agreement above. Adding or changing one needs a new agreement** (AGENTS.md, « Checks are never bypassed »). Removing one needs none.

## Consequences

- A dependency update that brings a new series, or drops one, turns its pull request red. A dead entry is removed on the same branch; a new one is first avoided by moving a version, then asked for. A grouped update is blocked by one such entry.
- cargo-machete reads `[dependencies]` only: it judges no development, build or `[target.….dependencies]` entry, and neither tool sees a feature that is enabled and not used: review holds those. `--with-metadata` would reach those tables, but it judges build dependencies without reading `build.rs`, which would need exceptions.
- Duplicates reached through development dependencies only are not judged (`multiple-versions-include-dev` stays off): they are not shipped.

## Sources

- [cargo-machete 0.10.1, `src/main.rs`](https://github.com/bnjbvr/cargo-machete/blob/v0.10.1/src/main.rs) (exit codes, errors per manifest).
- [cargo-hack 0.6.48](https://github.com/taiki-e/cargo-hack/blob/v0.6.48/README.md) (`--each-feature`).
- [cargo-deny 0.22.3, the `bans` configuration](https://github.com/EmbarkStudios/cargo-deny/blob/0.22.3/docs/src/checks/bans/cfg.md) and [package specs](https://github.com/EmbarkStudios/cargo-deny/blob/0.22.3/docs/src/checks/cfg.md).
- [Cargo, `build.warnings`](https://doc.rust-lang.org/cargo/reference/config.html#buildwarnings).

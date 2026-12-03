# ADR-0011: Tauri version alignment

- Status: Accepted
- Date: 2026-12-03
- Tickets: JAR-3
- Supersedes: the Tauri crate/npm alignment rules of [ADR-0008](ADR-0008-dependency-version-policy.md). Its other dependency rules are unchanged.

## Context

ADR-0008 asks for the same minor version of the Tauri crates and npm packages, and names `tauri`, `tauri-build`, `@tauri-apps/api` and `@tauri-apps/cli` together. The current lockfiles have `tauri`, `@tauri-apps/api` and `@tauri-apps/cli` 2.13.0, but `tauri-build` 2.8.0.

The official Tauri guide requires the same minor version only between the `tauri` crate and `@tauri-apps/api`, whose JavaScript calls rely on the Rust backend. It requires exact versions for corresponding Tauri plugin crates and npm packages. It does not require `tauri-build` to share the `tauri` minor version.

A CI check copied literally from ADR-0008 would therefore reject the current, upstream-compatible lockfile.

## Decision

- `tauri` and `@tauri-apps/api` must have the same major and minor version.
- The project additionally keeps `@tauri-apps/cli` on that same major and minor version.
- When an `@tauri-apps/plugin-*` npm package is present, its version must exactly match the corresponding `tauri-plugin-*` Cargo crate.
- `tauri-build` is resolved by Cargo to an upstream-compatible version and is not required to share the `tauri` minor version.
- The checks use the committed `Cargo.lock` and `package-lock.json`, and reject prerelease package versions.
- The stable-release, MSRV, Node.js and TypeScript rules of ADR-0008 remain in force.

## Consequences

- CI can enforce the compatibility rule without falsely rejecting `tauri-build` 2.8.0 with `tauri` 2.13.0.
- CLI upgrades remain deliberate and aligned even though the upstream guide does not require them.
- Adding a JavaScript plugin API without its matching Cargo crate, or with a different patch version, fails CI.
- The version checker is covered by Node built-in tests, including the intentionally independent `tauri-build` version.

## Sources

- [Tauri: updating dependencies](https://v2.tauri.app/develop/updating-dependencies/): API minor-version and plugin exact-version synchronization.
- Repository `Cargo.lock` and `package-lock.json` on 2026-12-03.

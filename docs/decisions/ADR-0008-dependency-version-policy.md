# ADR-0008: Dependency version policy

- Status: Accepted; the Tauri version alignment rules superseded by [ADR-0011](ADR-0011-tauri-version-alignment.md); the exception of [ADR-0040](ADR-0040-ort-release-candidate-for-the-wake-word.md) for `ort` and `ort-sys` is superseded, so this policy applies in full; the MSRV check in CI superseded by [ADR-0152](ADR-0152-three-ci-checks-removed.md)
- Date: 2026-12-03
- Tickets: JAR-1, JAR-3

## Context

During JAR-1, an MSRV of 1.85 made Cargo's MSRV-aware resolver keep the `tauri` crate on 2.11 while the npm packages were on 2.13. Tauri requires both sides on the same minor version.

## Decision

- **Stable releases only.** No alpha, beta or release candidate in the build (for example Tauri 3 alpha, `tauri-specta` RC).
- **MSRV 1.101**, the latest stable Rust when it was raised (2026-12-24, JAR-570). Users get a compiled program, so only those who build Jarvis are concerned, and `rustup update stable` is enough. It lets in the dependencies the former 1.94 held back (`parking_lot` 0.13 and `sysinfo` 0.40 need 1.95). Raise it when a needed dependency requires it, never silently fall back to older dependencies: going back to `tauri-plugin-dialog` 2.8.4 would have taken `tauri`, `wry`, `tao` and the GTK crates down with it (JAR-265).
- **Tauri crate and npm packages on the same minor**: `tauri` / `tauri-build` (crate) and `@tauri-apps/api` / `@tauri-apps/cli` (npm).
- **TypeScript 6** until `svelte-check` supports a stable TypeScript 7.
- **Node.js** `^20.19.0 || >=22.12.0`, declared in `engines`, as required by Vite 8.
- Every version claim is checked against the official docs or changelog before it is written down.

## Consequences

- CI (JAR-3) checks the MSRV and the Tauri crate/npm alignment.
- Upgrades are deliberate: bump, run all checks, record the reason in the PR.

## Sources

- [Tauri: updating dependencies](https://v2.tauri.app/develop/updating-dependencies/): keep `@tauri-apps/api` and the `tauri` crate on the same minor version.
- [tauri CHANGELOG](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri/CHANGELOG.md), 2.13.0: "Set MSRV to 1.92."
- [Cargo resolver](https://doc.rust-lang.org/cargo/reference/resolver.html): resolver "3" prefers versions compatible with `rust-version`.
- [svelte-check](https://github.com/sveltejs/language-tools/tree/master/packages/svelte-check): TypeScript 7.0 not supported.
- [Vite guide](https://vite.dev/guide/): "Vite requires Node.js version 20.19+, 22.12+."

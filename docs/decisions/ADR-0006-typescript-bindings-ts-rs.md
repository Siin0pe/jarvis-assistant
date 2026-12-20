# ADR-0006: TypeScript bindings generated with ts-rs

- Status: Accepted
- Date: 2026-12-03
- Tickets: JAR-2, JAR-3

## Context

The spec requires protocol types to be defined once in Rust (serde) and generated in TypeScript for the HUD (§6.7). Hand-written types on both sides drift apart, and the error only shows at runtime.

## Decision

Use [`ts-rs`](https://github.com/Aleph-Alpha/ts-rs) 12 in `jarvis-protocol`, starting with the first types of JAR-2.

| Option | Version (2026-12-03) | Verdict |
|---|---|---|
| `ts-rs` | 12.0.1, stable | Chosen |
| `specta` + `tauri-specta` | 2.0.0-rc.28 / rc.29 | Also types commands and events, but still release candidates |
| `typeshare` | 1.0.x, stable | Needs a separate CLI step |

Setup:

- `ts-rs = { version = "12", features = ["serde-json-impl"] }`.
- `.cargo/config.toml` `[env]`: `TS_RS_EXPORT_DIR` pointing to the HUD (for example `crates/jarvis-shell/src/lib/protocol`, `relative = true`) and `TS_RS_LARGE_INT = "number"`, so every machine and the CI generate the same files.
- Generated files are committed. CI regenerates them and fails on `git diff --exit-code` (JAR-3).
- `invoke()` / `listen()` stay hand-written in one small module that uses the generated types.

## Consequences

- No runtime cost: the TypeScript types are erased at build, and the IPC carries the same serde JSON.
- A changed Rust type shows up as `svelte-check` errors in the HUD. A new contributor stays in sync without knowing the whole codebase.
- Small build cost: one proc macro for `jarvis-protocol`. Files are written by `cargo test`, not by the app build.
- Protocol types stay plain: complex generics map poorly.

Pitfalls found in a test on 2026-12-03 (edition 2024, Rust 1.92, ts-rs 12, checked with `tsc` 6.0.3 strict and `verbatimModuleSyntax`):

- `serde_json::Value` (tool arguments) needs the `serde-json-impl` feature; it maps to a `JsonValue` type.
- 64-bit and 128-bit integers map to `bigint` by default while serde_json sends a JSON `number`: `TS_RS_LARGE_INT = "number"` fixes it. Keep values below 2^53; use strings for random or hashed IDs.
- On a tagged enum, `rename_all` renames variants only, not their fields (serde's own behaviour): add `rename_all_fields = "camelCase"`.
- What worked: `import type` between generated files, tagged enums as discriminated unions, unit enums as string unions, `Option<T>` as `T | null`, JSON matching the generated types exactly.

## Sources

- [ts-rs on docs.rs](https://docs.rs/ts-rs/latest/ts_rs/): export on `cargo test` to `TS_RS_EXPORT_DIR`; `serde-compat` on by default; MSRV 1.88.
- [ts-rs README](https://github.com/Aleph-Alpha/ts-rs): `TS_RS_LARGE_INT`.
- Project specification, §6.7.

# Setup

## Requirements

| Tool | Version | Why |
|---|---|---|
| Windows | 10 (1803+) or 11, x64 | Only supported platform ([ADR-0001](decisions/ADR-0001-windows-only.md)) |
| WebView2 | Preinstalled on these versions | Tauri's webview |
| Microsoft C++ Build Tools | "Desktop development with C++" workload | Required by Tauri ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)) |
| Rust | Stable via rustup, MSVC toolchain (`rustup default stable-msvc`), **1.92 or newer** | MSRV set by Tauri 2.13. `rust-toolchain.toml` installs rustfmt and clippy |
| Node.js | 20.19+ or 22.12+, LTS recommended | Required by Vite 8 ([Vite guide](https://vite.dev/guide/)). Enforced by `engines` in `package.json` |
| npm | Comes with Node.js | npm workspaces |

Version rules (stable releases only, Tauri crate and npm packages on the same minor) are in [ADR-0008](decisions/ADR-0008-dependency-version-policy.md).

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
| Run Rust tests (and regenerate the TypeScript bindings) | `cargo test --workspace --all-features` |
| Build Rust docs | `cargo doc --workspace --no-deps` |
| Type-check the frontend | `npm run check` (svelte-check) |
| Audit npm dependencies | `npm audit` |

Before pushing, run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features`, `cargo test --workspace --all-features` and `npm run check`. `--all-features` matters: without it, the tests of the protocol mocks (`mock` feature) do not run. They must pass with zero warnings. CI will enforce the same checks (JAR-3).

`cargo test` also regenerates the TypeScript bindings of the protocol and the HUD's JSON fixtures ([ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md)). Commit the regenerated files with the Rust change.

## Code conventions

- Dependencies and lints are declared once in the root `Cargo.toml`. Each crate inherits them with `workspace = true`.
- Clippy `all` and `pedantic` are on. `unwrap()`, `expect()`, `dbg!` and `print*!` are warned outside tests.
- Every `#[allow]` carries a `reason = "..."`.
- Every public item is documented (`missing_docs`). Public functions returning `Result` or able to panic have `# Errors` / `# Panics` sections (clippy `missing_errors_doc`, `missing_panics_doc`).
- Errors: `thiserror` in libraries, `anyhow` in binaries. Logging through `tracing`.
- Line endings are LF everywhere (`.gitattributes`).

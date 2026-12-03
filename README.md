# jarvis-assistant

Local voice assistant for Windows: local language model (llama-server), offline voice, HUD interface built with Tauri 2.

## Requirements

- Windows 10 (1803+) or 11, with WebView2 (preinstalled on these versions)
- Stable Rust via rustup with the MSVC toolchain (`rustup default stable-msvc`), **MSRV 1.92** (required by Tauri 2.13). `rust-toolchain.toml` installs rustfmt and clippy.
- Node.js 20.19+ or 22.12+ (required by Vite 8), LTS recommended, and npm
- [Tauri prerequisites for Windows](https://v2.tauri.app/start/prerequisites/) (MSVC Build Tools)

## Getting started

```sh
npm install           # frontend dependencies (npm workspaces)
cargo build           # the whole Rust workspace
npm run tauri dev     # run the HUD in dev mode
```

## Layout

```
crates/
  jarvis-protocol/    shared contracts: messages, events, traits
  jarvis-core/        agent engine: llama-server, agent loop, tools, sessions, memory
  jarvis-voice/       microphone, wake word, speech recognition and synthesis
  jarvis-cli/         `jarvis` binary, talks to the core over a named pipe
  jarvis-shell/       Tauri 2 HUD (Svelte 5 + Vite/TS frontend, src-tauri/)
plugins/              built-in plugins (jarvis.files, jarvis.office…)
docs/                 technical research and design documents
```

## Conventions

- Dependencies and lints are declared once in the root `Cargo.toml`. Each crate inherits them with `workspace = true`.
- Errors: `thiserror` in libraries, `anyhow` in binaries. Logging through `tracing`.
- No `unwrap()` or `expect()` outside tests (clippy lint). Every exception carries `#[allow(..., reason = "...")]`.
- Every public item is documented (`missing_docs`).
- Before pushing:

  ```sh
  cargo fmt --all
  cargo clippy --workspace --all-targets
  cargo test --workspace
  npm run check         # svelte-check (frontend types)
  ```

## Workflow

Tickets live in Linear, team **JAR**.

Branches: `main`, `develop`, then one branch per ticket named `feat/jar-N` (or `fix/jar-N`).
Commits follow [Conventional Commits](https://www.conventionalcommits.org/), with `Refs: JAR-N` or `Fixes: JAR-N` in the footer.

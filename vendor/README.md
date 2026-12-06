# Vendored code

Code copied into this repository instead of depended on, because the version Jarvis needs is not on crates.io and `deny.toml` refuses git dependencies (ADR-0042). These folders stay out of the workspace (`exclude` in the root `Cargo.toml`): workspace members use them as path dependencies, and the workspace's lints and the file-length check do not apply to them. The code stays as upstream wrote it, apart from the changes listed below, each also marked « Jarvis: » in the code.

To update a folder: copy the new upstream commit over it, apply the changes below again, update the commit here and in its `Cargo.toml`, and check `cargo deny check` and the MSRV.

## `xn-ptts/`: the `ptts` crate

- **Source**: [gabrieldemarmiesse/xn-ptts](https://github.com/gabrieldemarmiesse/xn-ptts), branch `pocket-tts-small-models`, at commit `7efa26973f81bba42cf2ace8da2c1eb9b605d54d` (« feat: `flow_lm.lut_rank`, a low-rank text table »). It is a fork of [gradium-ai/xn-ptts](https://github.com/gradium-ai/xn-ptts) that adds what Kyutai's Pocket TTS models need. Kyutai's Rust port pins that same commit.
- **License**: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`, copied from the fork).
- **Copied**:
  - `ptts/src/` (the library);
  - `ptts/README.md`;
  - `ptts/tests/fixtures/config.json`, which the library's unit tests read.
- **Left out**:
  - the command (`ptts/src/bin/`), the examples, the integration tests;
  - the other crates of the fork's workspace (servers, Python, WebAssembly, Core ML, mobile).
- **Changed**:
  - `ptts/Cargo.toml` writes out the fork's workspace fields.
  - It keeps only the features `hf` and `audio`. The `#[cfg]`s of the features left out (`hub`, `cuda`, `metal`, `vulkan`) are declared as known cfgs that no build turns on.
  - It drops `tracing-subscriber`, which only the command used.
- **Version**: `0.4.0-rc.3`, the fork's, a pre-release allowed by `check-prereleases.mjs` (ADR-0042).

## `pocket-tts/`: Kyutai's Rust port, as a library

- **Source**: [kyutai-labs/pocket-tts](https://github.com/kyutai-labs/pocket-tts), folder `rust/`, at commit `e6d97d446bb145d0f188088e8f589753354ffe09` (2026-12-06, version 4.0.1). The crate is `publish = false` upstream: a command, not on crates.io.
- **License**: MIT (`LICENSE`, copied from the repository's root).
- **Copied**: `rust/src/` `config.rs`, `defaults.rs`, `model.rs`, `rng.rs`, `text.rs`, `tokenizer.rs`, `weights.rs`, and the configs `pocket_tts/config/french.yaml` and `english.yaml`.
- **Left out**: `main.rs`, `server.rs`, `audio.rs`, `logging.rs`, `download.rs`, `build.rs`, and the other configs.
- **Changed**:
  - **`lib.rs`** is new: it declares the modules.
  - **`download.rs`** is replaced. Jarvis downloads its models through `jarvis-models`, so this copy reads local paths only and refuses `hf://` and `http(s)://`.
  - **Configs:**
    - `french.yaml` and `english.yaml` are converted to JSON (`config/*.json`) and embedded by `config.rs`, not by a build script.
    - They are parsed with `serde_json`, not `serde_yaml`, which is unmaintained.
    - A custom config is a `.json` file.
    - The config tests are rewritten for JSON. The tests of the configs left out are dropped.
  - **`tokenizer.rs`** reads `tokenizer.json` only (Hugging Face `tokenizers`). The SentencePiece `.model` of community models, which builds C++, is left out.
  - **`model.rs`**:
    - Cloning a voice from a recording is left out: it needs the gated weights and an audio decoder. `get_state_for_audio_prompt` loads voice states only, predefined or exported.
    - The code this leaves unused is marked `#[expect(dead_code)]`, or `#[allow(dead_code)]` for the `encoder` field, which Rust 1.92 does not report as dead.

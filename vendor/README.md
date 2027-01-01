# Vendored code

Code copied into this repository instead of depended on, because the version Jarvis needs is not on crates.io and `deny.toml` refuses git dependencies, or because the published version depends on an unmaintained crate (ADR-0244). These folders stay out of the workspace (`exclude` in the root `Cargo.toml`): workspace members use them as path dependencies, and the workspace's lints and the file-length check do not apply to them. The code stays as upstream wrote it, apart from the changes listed below, each also marked « Jarvis: » in the code.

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
- **Version**: `0.4.0-rc.3`, the fork's, a pre-release allowed by `check-prereleases.mjs` (ADR-0244).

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
    - The decoder checks the stop flag before each batch of frames, and drops the frames still queued when it is set (JAR-128): upstream, a stop ends the generation, but the decoder still decodes every frame queued, up to 750 ms on the reference machine under load. The decoder also takes at most 4 frames (320 ms) a pass: upstream it takes every frame queued, and under load its batches doubled (1, 2, 5, 10, 21 frames), each one a wait for a stop.

## Crates of crates.io without `paste`: `pulp/`, `xn-gemm/`, `tokenizers/`

`paste` is unmaintained ([RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436)). On 2026-12-06 no published stable version of these crates had left it: `pulp` uses it from 0.22.1 to 0.22.3, the latest; `xn-gemm` 0.20.2 is its latest; only the release candidates of `tokenizers` 1.0 dropped it. The project patches them itself (ADR-0244). Each crate is copied from its crates.io package at the version `Cargo.lock` had, and takes [`pastey`](https://github.com/as1100k/pastey) 0.2.3 (MIT OR Apache-2.0), the maintained fork of `paste` with the same macro, in place of `paste`. They keep their names and versions and replace the crates.io ones through `[patch.crates-io]` in the root `Cargo.toml`. `cargo tree -i paste` is empty.

| Folder | Crate and version | Upstream commit (`.cargo_vcs_info.json`) | License |
|---|---|---|---|
| `pulp/` | `pulp` 0.22.3 | [sarah-quinones/pulp](https://github.com/sarah-quinones/pulp) `5eb07fd7b68edf0a5e19f71737d315f72a510295` | MIT |
| `xn-gemm/xn-gemm*/` | `xn-gemm`, `xn-gemm-common`, `-c32`, `-c64`, `-f16`, `-f32`, `-f64` 0.20.2 | [gradium-ai/gemm](https://github.com/gradium-ai/gemm) `f74bc3c2b5c668d9de964b8f4f6151bff97d0f21` | MIT |
| `tokenizers/` | `tokenizers` 0.23.2 | [huggingface/tokenizers](https://github.com/huggingface/tokenizers) `88a4498ad4ea1a9487b0a9b0ff881383fd5a06a3` | Apache-2.0 |

- **Copied**: the package's `Cargo.toml` (as cargo normalized it for crates.io), `LICENSE`, `README.md`, `src/`, and `build.rs` for `pulp`.
- **Left out**: benches, examples, tests, and their entries and dev-dependencies in `Cargo.toml`.
- **Changed**, each marked « Jarvis: »:
  - `Cargo.toml`: `pastey = "0.2.3"` in place of `paste = "1"`, in `pulp`, `xn-gemm-common`, `xn-gemm-c32`, `xn-gemm-c64` (whose `gemm_cplx_def!` call expands to `paste!`) and `tokenizers`. `xn-gemm`, `-f16`, `-f32`, `-f64` declared `paste` without using it: the dependency is removed.
  - Source: `paste::paste!` and `use paste::paste` become `pastey::paste!` and `use pastey::paste`: `pulp/src/lib.rs` (one import for its 80 uses), `xn-gemm-common/src/gemm.rs` (one), `tokenizers/src/utils/mod.rs` (two).
- **To update**: when a release of these crates drops `paste` (`pulp`, `xn-gemm`, or `tokenizers` 1.0 once it no longer brings `fxhash`, unmaintained too: [TODO.md](../TODO.md)), remove the folder and its `[patch.crates-io]` line. Until then, a version bump copies the new package and applies the same change.

## `rolling-file/`: the log rotation, without `chrono`

`chrono` is unmaintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)), with no safe upgrade. On 2026-12-07 `rolling-file` 0.2.0, the latest, was the only crate that pulled it, and no advisory exception is taken. `jarvis-storage` rotates its logs by size only and never reads a date from the crate.

- **Source**: the crates.io package `rolling-file` 0.2.0, upstream [Axcient/rolling-file-rs](https://github.com/Axcient/rolling-file-rs) at commit `39110315616248dc290edcc5ea05c213a92c35f5` (`.cargo_vcs_info.json`).
- **License**: MIT OR Apache-2.0 (`LICENSE`, copied from the package).
- **Copied**: the package's `Cargo.toml` (as cargo normalized it for crates.io), `LICENSE`, `README.md`, `rustfmt.toml`, `src/`.
- **Changed**, each marked « Jarvis: »:
  - `Cargo.toml`: `jiff = "1"` (the workspace's) in place of `chrono = "0.4.23"`.
  - `src/lib.rs`: the rolling condition takes a `jiff::civil::DateTime` (the local wall clock) in place of `chrono::DateTime<Local>`; `write` reads `jiff::ZonedDateTime::now().datetime()`; `RollingFrequency::equivalent_datetime` truncates with `Date::at`, which cannot fail, where chrono's `with_ymd_and_hms(…).unwrap()` panicked on a local time skipped by a DST change. The crate's own tests take the same dates through `jiff::civil::date(…).at(…)`; they pass (`cargo test --manifest-path vendor/rolling-file/Cargo.toml`).
- It replaces the crates.io crate through `[patch.crates-io]`. `cargo tree -i chrono --target all --all-features` is empty (`Cargo.lock` still lists `chrono` as an optional dependency of `serde_with` that no build turns on).
- **To update**: when a release of `rolling-file` drops `chrono`, remove the folder and its `[patch.crates-io]` line.

## `dua-trash/`: the recycle bin, on `jiff` 1

`files.delete` sends a filled folder to the recycle bin through it ([ADR-0239](../docs/decisions/ADR-0239-permissions.md)). On Linux, the published 0.1.0, the only version, asks for `jiff` 0.2 beside the workspace's `jiff` 1: `deny.toml` refuses a crate locked twice ([ADR-0250](../docs/decisions/ADR-0250-development-and-ci.md)).

- **Source**: the crates.io package `dua-trash` 0.1.0, upstream [Byron/dua-cli](https://github.com/Byron/dua-cli), folder `crates/dua-trash`, at commit `32614f4e77aa7827ddf3692082604b3321296d13` (`.cargo_vcs_info.json`).
- **License**: MIT (`LICENSE`, copied from the repository's root: the package holds none).
- **Copied**: the package's `Cargo.toml` (as cargo normalized it for crates.io), `src/`.
- **Left out**: the integration tests (`tests/`).
- **Changed**, each marked « Jarvis: »:
  - `Cargo.toml`: `jiff = "1"` in place of `jiff = "0.2.18"`, and no `[[test]]`.
  - `src/freedesktop/mod.rs`: the trash's date reads `jiff::ZonedDateTime::now()`, the name `jiff` 1 gives `Zoned`. The code of Windows and macOS is untouched.
- It replaces the crates.io crate through `[patch.crates-io]`.
- **To update**: when a release of `dua-trash` takes `jiff` 1, remove the folder and its `[patch.crates-io]` line.

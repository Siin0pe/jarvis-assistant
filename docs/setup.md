# Setup

## Requirements

| Tool | Version | Why |
|---|---|---|
| Windows | 10 (1803+) or 11, x64 | Reference platform ([ADR-0234](decisions/ADR-0234-systems.md)); the setup below is the Windows one |
| Linux | x86_64, glibc distributions | Development builds only. Needs `webkit2gtk-4.1` and its libraries ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)), plus `pkg-config` and `libdbus-1-dev` for the Secret Service store, `libasound2-dev` (ALSA) for the microphone, and `libssl-dev` for the model downloads of `jarvis-models` (HTTPS through the system's OpenSSL) |
| macOS | aarch64 (Apple silicon) | Not checked by CI and not released ([ADR-0234](decisions/ADR-0234-systems.md)): the code is kept but may not compile; a build needs the Xcode command line tools ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)) |
| WebView2 (Windows) | Preinstalled on these versions | Tauri's webview |
| Microsoft C++ Build Tools (Windows) | "Desktop development with C++" workload, **MSVC 14.50 or newer** (Visual Studio 2026 Build Tools, v145) | Required by Tauri ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)). The prebuilt sherpa-onnx libraries the build downloads are built with MSVC 14.50, and the linker must be at least as recent as the newest tools that built its inputs ([Microsoft: C++ binary compatibility](https://learn.microsoft.com/cpp/porting/binary-compat-2015-2017#restrictions-on-binary-compatibility)): an older MSVC (14.4x, Visual Studio 2022) fails the link with unresolved symbols. Update it with the Visual Studio Installer, then `cargo clean` before building again. |
| Rust | Stable via rustup, **1.101 or newer**; on Windows the MSVC toolchain (`rustup default stable-msvc`) | The MSRV ([ADR-0250](decisions/ADR-0250-development-and-ci.md)), which CI does not check ([ADR-0250](decisions/ADR-0250-development-and-ci.md)): `rustup update stable` when yours is older. `rust-toolchain.toml` installs rustfmt and clippy |
| Node.js | 20.19+ or 22.12+, LTS recommended; CI uses the exact version in `.node-version` | Required by Vite 8 ([Vite guide](https://vite.dev/guide/)). Enforced by `engines` in `package.json` |
| npm | Comes with Node.js | npm workspaces |

Version rules are in [ADR-0250](decisions/ADR-0250-development-and-ci.md), with Tauri version alignment clarified by [ADR-0250](decisions/ADR-0250-development-and-ci.md).

## Commands

Run from the repository root.

| Goal | Command |
|---|---|
| Install frontend dependencies (also points git at `.githooks/`, so `git push` runs the local CI first) | `npm install` |
| Run the whole local CI, as the `pre-push` hook does | `npm run ci` (`.github/scripts/local-ci.mjs`; needs `JARVIS_TEST_SILERO_VAD` and `JARVIS_TEST_SPEECH_WAV` from `node .github/scripts/sherpa-onnx.mjs <folder>`) |
| Build the Rust workspace | `cargo build` |
| Run the HUD in dev mode | `npm run tauri dev` |
| Build the frontend only | `npm run build` |
| Format Rust code | `cargo fmt --all` |
| Lint Rust code | `cargo clippy --workspace --all-targets --all-features` |
| Run Rust tests (and regenerate the TypeScript bindings) | `cargo nextest run --workspace --all-features` ([cargo-nextest](https://nexte.st/), 0.9.131 or later; install it with `cargo install cargo-nextest --locked`) |
| Run Rust doctests | `cargo test --doc --workspace --all-features` |
| Build Rust docs | `cargo doc --workspace --no-deps --all-features` |
| Type-check the frontend | `npm run check` (svelte-check) |
| See the HUD replay a scripted stream | `npm run dev`, then open `http://localhost:1420/?demo=<name>` (`&t=<ms>` stops the clock, `&speed=<x>`), names in `crates/jarvis-shell/src/lib/protocol/fixtures/` |
| Test the HUD's design tokens (contrast of both themes) | `node --test crates/jarvis-shell/src/lib/design/contrast.test.mjs` |
| Test the rules of the capture bench's list and of the keyboard walk | `npm run test:bench -w jarvis-shell` |
| Walk the HUD's screens with the keyboard alone (not in CI) | `npm run keyboard -w jarvis-shell` ([what it checks](research/keyboard-and-silent-use.md)) |
| Capture the HUD's screens, beside their mockups, and their animations as GIFs | `npm run screens -w jarvis-shell` ([details](#hud-captures)) |
| Compare the validated mockup and the HUD, measuring each property gap | `npm run compare -w jarvis-shell -- --mockup <folder>` ([details](#hud-comparison)) |
| Lint the HUD: its TypeScript and Svelte, then its styles (no hard value, no control nor drawing outside `lib/ui/`) | `npm run lint -w jarvis-shell` |
| Show the design tokens in the HUD | `npm run dev`, then open `http://localhost:1420/?demo=tokens` (development only) |
| Test the HUD: its components (vitest, happy-dom), then the contrast of both themes | `npm test -w jarvis-shell` |
| Show the base components in each state | `npm run dev`, then open `http://localhost:1420/?demo=components` (`&theme=light` for the light theme; development only) |
| Check that no module imports one that imports it back, in every library and binary | `node .github/scripts/check-module-cycles.mjs` ([cargo-modules](https://lib.rs/crates/cargo-modules) builds the graph; install it with `cargo install cargo-modules@0.28.0 --locked`) |
| Check that each outside crate stays in the module that owns it | `node .github/scripts/check-crate-responsibilities.mjs` (the same cargo-modules graph; the map is in `check-crate-responsibilities/responsibilities.mjs`) |
| Check that a workspace crate depends only on the crates its entry allows | `node .github/scripts/check-crate-graph.mjs` (the allowed edges and their reasons are in `check-crate-graph/graph.mjs`) |
| Check that no Rust file passes 800 lines | `node .github/scripts/check-file-length.mjs` |
| Check the files agents read: the root `AGENTS.md` at or below 6 KiB, each bullet at or below 500 characters, each rule file under its byte ceiling, each `AGENTS.md` chain within 32 KiB, a `CLAUDE.md` beside each `AGENTS.md`, no rule written twice, no broken link or reference, every cited repository path present, and every `node` file/glob and `npm` script in `Commands` present | `node .github/scripts/check-agent-docs.mjs` (ADR-0250) |
| Check the decision records: at most 20 files of at most 250 words, no number twice, every cited number exists | `node .github/scripts/check-adr.mjs` (ADR-0250) |
| Test the CI scripts | `node --test ".github/scripts/**/*.test.mjs"` |
| Check that no dependency is unused | `node .github/scripts/check-unused-dependencies.mjs` ([cargo-machete](https://github.com/bnjbvr/cargo-machete); `cargo install cargo-machete@0.10.1 --locked`) |
| Check that each feature of a crate builds alone | `node .github/scripts/check-features.mjs` ([cargo-hack](https://github.com/taiki-e/cargo-hack); `cargo install cargo-hack@0.6.48 --locked`) |
| Check the British spelling of the English prose | `node .github/scripts/check-spelling.mjs` ([codespell](https://github.com/codespell-project/codespell), with Python; `python -m pip install --require-hashes -r .github/scripts/check-spelling/requirements.txt`) |
| Check dependencies (advisories, licences, bans, sources) | `cargo deny --all-features check -D advisory-not-detected -D license-exception-not-encountered -D unmatched-skip -D unnecessary-skip` ([cargo-deny](https://github.com/EmbarkStudios/cargo-deny); `cargo install cargo-deny --locked`) |
| Audit npm dependencies | `npm audit` |
| Download and check the models of `models.lock` | `cargo run -p jarvis-models -- fetch` (see [Models](#models)) |
| Measure code coverage and open the HTML report (optional) | `cargo llvm-cov nextest --workspace --all-features --open` |

Code coverage needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) (`cargo install cargo-llvm-cov --locked`) and the `llvm-tools-preview` component (`rustup component add llvm-tools-preview`; cargo-llvm-cov offers to install it). On Windows it works with the MSVC toolchain, not with `x86_64-pc-windows-gnu` (cargo-llvm-cov README, "Platform Support"). Doctests are not measured: that needs nightly. Coverage is informative: there is no threshold.

The local CI compiles the machine's own system only. `cargo check --target` or `clippy-driver --target` for another system needs its std (`rustup target add`) and that system's native inputs: the sherpa-onnx static libraries of the target (`jarvis-voice/build.rs` and `.github/actions/sherpa-onnx`), ALSA's headers and library for `cpal` on Linux, OpenSSL for `native-tls`, and Apple's SDK for macOS. CI installs them on its Windows and Linux runners; macOS is out of CI (ADR-0234). No check reads the source for a system `cfg` outside a per-system module: review holds that rule ([ADR-0250](decisions/ADR-0250-development-and-ci.md)).

Before pushing, run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features`, `cargo nextest run --workspace --all-features`, `cargo test --doc --workspace --all-features` and `npm run check`. `--all-features` matters: without it, the tests of the protocol mocks (`mock` feature) do not run, and `cargo doc` reports the links to the `mock` module as broken. They must pass with zero warnings. CI enforces the same checks.

nextest runs each test in its own process. `.config/nextest.toml` kills a test after 30 s and runs a failed test once more: a test that passes on that second try is reported as flaky (`FLKY-FL`) and still fails the run, as a failure to fix. Plain `cargo test --workspace --all-features` still works but has no time limit.

### Worktrees

Prefer creating git worktrees outside the main checkout (for instance in a sibling folder) so Cargo and other tools never walk up into the main checkout's manifests. When a worktree is placed inside the repository under `.claude/worktrees/`, the root `Cargo.toml` excludes `.claude` in `[workspace] exclude`: without it, `cargo fmt --all` walks up from a vendored path dependency inside the worktree past the worktree's own `exclude = ["vendor", …]` to the main checkout's manifest and fails (`current package believes it's in a workspace when it's not`). The main checkout must be up to date with `main` so its `Cargo.toml` carries that exclusion.

Each git worktree builds into its own `target` folder (`CARGO_TARGET_DIR` set per worktree, never to another worktree's folder): cargo names a workspace member's artifacts by its path relative to the workspace root, so two worktrees sharing one folder overwrite each other's builds, and a test binary keeps the `CARGO_MANIFEST_DIR` of the worktree that built it. When a folder was shared, `cargo clean -p <crate>` the crates whose tests read files ([agent-work.md](rules/agent-work.md)).

One test is the exception: `crates/jarvis-model/tests/real_server.rs`, ignored by default, starts a real llama-server with a real model. A start may take up to 120 s ([ADR-0242](decisions/ADR-0242-model-engine.md); the spec's 60 s cold start is a target), so `.config/nextest.toml` gives this test binary 150 s: the 120 s start plus 30 s for the rest of the test. Run it with:

```powershell
$env:JARVIS_LLAMA_SERVER = "C:\path\to\llama-server.exe"
$env:JARVIS_TEST_MODEL = "C:\path\to\model.gguf"
cargo nextest run -p jarvis-model --test real_server --run-ignored only --no-capture
```

It prints the measured cold start.

### Voice libraries (sherpa-onnx)

`jarvis-voice` links the native sherpa-onnx libraries statically, with the ONNX Runtime they ship. The first build needs them, in one of two ways:

- **Default**: the `sherpa-onnx-sys` build script downloads the archive of the system from the sherpa-onnx GitHub release into `target/sherpa-onnx-prebuilt/` (network needed once; Windows: 128 MB, Linux: 24 MB, macOS: 22 MB). It checks no digest.
- **Checked** (what CI does): download, check by SHA-256 and extract them with the repository's script, then build with the variables it prints. It also fetches the model and the recording of the voice model tests.

  ```powershell
  node .github/scripts/sherpa-onnx.mjs "$env:LOCALAPPDATA\jarvis-dev\sherpa-onnx"
  # prints SHERPA_ONNX_LIB_DIR=…, JARVIS_TEST_SILERO_VAD=… and JARVIS_TEST_SPEECH_WAV=…
  $env:SHERPA_ONNX_LIB_DIR = "…"   # set each printed variable
  cargo build
  ```

  On Linux and macOS: `node .github/scripts/sherpa-onnx.mjs ~/.cache/jarvis-dev/sherpa-onnx`, then `export` each printed line. On Windows it takes the libraries built with the dynamic C runtime (`MD`), as Rust; the default download is the `MT` build, which the build script of `jarvis-voice` links with `/NODEFAULTLIB:libcmt`. Running it again downloads only what is missing or wrong.

The build script does not rerun when the files under `SHERPA_ONNX_LIB_DIR` change, only when the variable does: after changing the libraries, run `cargo clean -p sherpa-onnx-sys`. The test `linked_library_is_the_locked_release` fails when the linked library is not the release `Cargo.lock` holds.

The voice model tests load Silero VAD v5 and find the speech of a 60 s recording; they are ignored by default and run as part of `npm run ci` and CI. With the variables printed by `node .github/scripts/sherpa-onnx.mjs <folder>` set:

```sh
cargo nextest run --workspace --all-features --run-ignored only -E 'package(jarvis-voice) and not binary(stt_model) and not binary(short_words_model) and not binary(pocket_model) and not binary(wake_transcript_model)'
```

The speech recognition model tests (`crates/jarvis-voice/tests/stt_model.rs`) replay French and English sentences of `jarvis-bench`'s CI corpus into Nemotron 3.5 ASR Streaming. They run locally only, never in CI: the model is 653 MB unpacked per system, too large for the CI cache. Install the model with `jarvis-models` (see [Models](#models)), then name its folder:

```sh
cargo run -p jarvis-models -- fetch nemotron-3.5-asr-streaming-1120ms-int8 --dest ~/.local/share/jarvis-bench/models
JARVIS_TEST_STT_MODEL=~/.local/share/jarvis-bench/models/nemotron-3.5-asr-streaming-1120ms-int8 \
    cargo nextest run -p jarvis-voice --run-ignored only -E 'binary(stt_model)'
```

They run one at a time, with 90 s each: the model takes 17.5 s to load on the reference machine under load (`.config/nextest.toml`).

### Voice benches (jarvis-bench)

`jarvis-bench` replays a corpus of 16 kHz mono WAV files into a speech engine and writes a Markdown and a JSON report: word error rate after normalization, delays of the partial and final text after the speech, real-time factor, CPU and memory of the process, the machine and its background load. A corpus is a folder with `reference.jsonl` (one utterance per line: `audio`, `start`, `end`, `lang`, `text`) and the files it names; `crates/jarvis-bench/corpus/ci` is a small synthesized one, with its origin and licences.

```sh
cargo run --release -p jarvis-bench -- stt --corpus crates/jarvis-bench/corpus/ci --out <reports folder>
cargo run --release -p jarvis-bench -- stt --corpus <corpus> --out <reports folder> --load-cpu 4   # under stress-ng --cpu 4
```

`--speed 4` replays four times faster than real time and `--unpaced` as fast as the engine goes (real-time factor only). `--load-cpu N` starts `stress-ng --cpu N` (install it from the system's packages; there is none on Windows) before the measure and kills it with its workers after; the report gives the load and the machine's CPU during the measure. Measure one thing at a time, with no compilation running.

`jarvis-bench tts` speaks answers through the real sentence queue (`jarvis_voice::Speaker`) to an output that plays in real time, and reports the time from `speak()` to the first sample, the gaps between sentences, the real-time factor of each synthesis, CPU and memory, per language. The answers are one JSON object per line (`lang`, `sentences`); `crates/jarvis-bench/corpus/tts/answers.jsonl` holds ten French and ten English ones. Each language's voice is warmed up with one sentence before the measure. The voices of `models.lock` install with `cargo run -p jarvis-models -- fetch`:

```sh
cargo run --release -p jarvis-bench -- tts --answers crates/jarvis-bench/corpus/tts/answers.jsonl --out <reports folder> \
    --engine kyutai-pocket --voice fr=<data>/models/pocket-tts-fr-estelle --voice en=<data>/models/pocket-tts-en-azelma \
    --threads 2 --load-cpu 4 --load-nice 10
```

`--wav-out <folder>` keeps the speech of each answer for listening, `--repeat N` speaks the answers N times, `--engine fake` checks the bench without a model, and `--load-nice 10` runs the load below the bench's priority, as Jarvis's voice threads would run above other programs (Unix). `--precision f32|int8` chooses the weights (by default int8 where the processor has AVX2 and FMA). To check that a voice is understood, transcribe its `--wav-out` files with `jarvis-bench stt` (a corpus of 16 kHz WAV files and their text): a faster setting can lose words.

`jarvis-bench echo` measures the echo canceller: each utterance of a corpus is said over Jarvis's voice (a folder of 16 kHz WAV files, played in a loop from the scene's start) heard through a simulated room, and the microphone goes through `jarvis_voice::EchoCanceller` as the listening thread reads it. The report gives the echo return loss enhancement over the echo alone, the voice's level kept, the voice over what is left of the echo, and the canceller's real-time factor. The folders `voice/`, `mic/` and `aec/` it writes are corpora for `jarvis-bench stt`: the word error rate on each. `--jarvis-stops-after-ms N` stops Jarvis N ms after the person starts, as a barge-in does; without it Jarvis speaks over the whole utterance.

```sh
cargo run -p jarvis-bench -- echo --played <Jarvis's voice, 16 kHz WAV> --corpus <corpus fr> --out <folder> \
  --voice-to-echo-db 0 --delay-ms 80 --rt60-ms 300
cargo run --release -p jarvis-bench -- stt --engine transducer --model <models>/nemotron-3.5-asr-streaming-1120ms-int8 \
  --unpaced --corpus <folder>/aec --out <reports folder>
```

The tests (`cargo nextest run` or `cargo test`) also regenerate the TypeScript bindings of the protocol and the HUD's JSON fixtures ([ADR-0247](decisions/ADR-0247-hud.md)). Commit the regenerated files with the Rust change.

To answer, the app needs llama-server and a model ([ADR-0235](decisions/ADR-0235-core-and-adapters.md)); the start error names what is missing. In development, point to llama-server with `JARVIS_LLAMA_SERVER` (the Windows installer ships it next to the executable). With no profile in `config.toml`, the catalogue of `models.lock` applies and the first start downloads the model ([ADR-0243](decisions/ADR-0243-models.md)). To use another model, describe its profile in `%LOCALAPPDATA%\Jarvis\config.toml` and put its file in `<data>/models/`; the profiles written there replace the catalogue:

```toml
[[profiles]]
name = "standard"
kind = "standard"
baseUrl = "http://127.0.0.1:8080"
model = "Qwen3.8-27B-Q4_K_M.gguf"
ctxSize = 32768
local = true
```

The window opens at once; a typed request is refused until the model is ready (`model.health`). The voice and the built-in plugins start with the application: a part of the voice that cannot start (a model missing from `<data>/models/`, no microphone) is one `voice.health` and typing keeps working, and a plugin that is off by default (`jarvis.files`) is turned on in the Settings.

To try a change in the app as a user would, on Windows, `scripts/dev/tester.mjs` starts the debug build on a data folder of its own, writes to Jarvis, clicks, captures the window and closes it. It takes the models from the installed Jarvis by hard links, so nothing is copied or downloaded; it needs the 8 GB profile's model there, `JARVIS_LLAMA_SERVER`, and no other Jarvis running:

```sh
cargo build -p jarvis-shell            # and the plugins the trial needs, for example -p jarvis-reminders
node scripts/dev/tester.mjs start --fresh
node scripts/dev/tester.mjs say "Quels sont mes rappels ?"   # refuses a confirmation card, unless --accept
node scripts/dev/tester.mjs screen capture.png
node scripts/dev/tester.mjs stop
```

A real trial acts on the machine: with `--accept`, a tool that changes a file or the volume does it. The other commands are at the top of the script.

To run the app without a model on Linux or macOS, `scripts/dev/fake-llama-server.py` (Python 3, standard library only) stands in for llama-server: it reads `--host` and `--port` and streams scripted answers, the same as the shell's tests (`tests/support/fake_llama.rs`): « Raconte … » gets a long answer word by word, to interrupt; « Montre … » calls `ui.show`, which opens a « Je continue ? » card with `validation = "all"` in `permissions.toml`; anything else gets a short answer. Point `JARVIS_LLAMA_SERVER` at it (Unix only: Windows cannot start a `.py` file as a program), and give the profile any model file name, with an empty file of that name in `<data>/models/`:

```sh
export JARVIS_DATA_DIR=/tmp/jarvis-data JARVIS_LLAMA_SERVER=$PWD/scripts/dev/fake-llama-server.py
mkdir -p $JARVIS_DATA_DIR/models && touch $JARVIS_DATA_DIR/models/fake.gguf
printf '[[profiles]]\nname = "standard"\nkind = "standard"\nbaseUrl = "http://127.0.0.1:8080"\nmodel = "fake.gguf"\nctxSize = 4096\nlocal = true\n' > $JARVIS_DATA_DIR/config.toml
printf 'revision = 0\nvalidation = "all"\nrules = []\nprotectedFolders = []\n' > $JARVIS_DATA_DIR/permissions.toml
npm run tauri dev
```

The app writes its logs to `logs/jarvis.log` in the data folder (`%LOCALAPPDATA%\Jarvis` on Windows, or `JARVIS_DATA_DIR`), one JSON object per line. For more detail, set the `RUST_LOG` environment variable before starting the app, for example to `debug` or `jarvis_core=trace,info`; the default is `info`. A filter the app cannot read stops the start, and so does a bare word that is not a level (`debg`, or a target without its level such as `jarvis_core`: write `jarvis_core=trace`). A release build on Windows has no console: an error that stops the start is shown in a message box, and logged when the logs could be opened; a panic is logged.

## HUD mockups

The HUD follows the validated mockup ([HUD comparison](#hud-comparison)). The boards of [`docs/design/mockups/`](design/README.md) are historical. Their HTML and CSS sources (`*.dc.html`, `canvas.json`) are not versioned: anyone reading a value takes them from the folder named by `JARVIS_MOCKUPS_DIR`, which holds `png/` and `sources/` (on the shared Linux server, `/root/.local/share/jarvis-bench/maquettes`). Read the sources as text, never run them.

```sh
export JARVIS_MOCKUPS_DIR=/root/.local/share/jarvis-bench/maquettes
```

## App icon

The app icon's source is [`crates/jarvis-shell/src-tauri/icons/icon.svg`](../crates/jarvis-shell/src-tauri/icons/icon.svg). After a change to it, regenerate the icons with `npx tauri icon src-tauri/icons/icon.svg -o <folder>` from `crates/jarvis-shell`, then copy into `src-tauri/icons/` only the files already there (the Android and iOS folders it also writes are not used). Then run `node scripts/installer-images.mjs` from `crates/jarvis-shell`: it redraws the NSIS installer's header and sidebar images (`src-tauri/icons/installer-*.bmp`) from `icon.png`.

## HUD captures

`npm run screens -w jarvis-shell` starts Vite on a free port from 1430, opens every entry of [`crates/jarvis-shell/bench/screens.list.mjs`](../crates/jarvis-shell/bench/screens.list.mjs) in Chromium with Playwright, and writes to `crates/jarvis-shell/screens/` (not versioned, emptied at each run):

- `<name>.png`, the window at 1440 × 900 (or the entry's `viewport`), and `<name>.reduced.png`, with `prefers-reduced-motion: reduce`;
- `<name>.side-by-side.png`, when the entry names a `mockup` region: that region of the board of `docs/design/mockups/` on the left, at the same scale, the capture on the right, under the entry's title. The montage is drawn in a canvas of the Playwright page, with no native image library;
- `<name>.gif` and `<name>.reduced.gif`, when the entry declares an `animation` (start, 2 to 6 s, 15 to 30 frames per second): the bench sets the demo clock to each frame's instant (`&t=`), captures it, and encodes the frames with `gifenc` (MIT, pure JavaScript), 720 px wide, narrower until the GIF fits 5 MB;
- `manifest.json`, the files of each entry and the tickets they go to.

Every image is taken at a fixed instant of the demo clock, never in real time, so two runs give the same images; a part that loads after the first render marks itself `aria-busy="true"` until it is done, and the bench waits for it. Playwright stops CSS animations before each capture: what moves on a screen reads the demo clock (`HudStore`'s `Clock`), or it shows in no GIF. The run fails when a page shows an error or nothing within 15 s, or on any console error. `--only tokens,diag` captures those entries alone. A HUD ticket adds its screens, states and animations to the list (`bench/list.mjs` documents and checks each field).

`playwright` is pinned to 1.64.0, whose Chromium (headless shell revision 1248) is already in `~/.cache/ms-playwright` on the shared server; elsewhere, install it once with `npx playwright install chromium-headless-shell`.

**Posting the images to a Linear ticket.** Give the entries the ticket in their `tickets`, run `npm run screens`, then:

```sh
npm run -s screens:publish -w jarvis-shell -- JAR-134
```

prints each image with its content type and exact size in bytes. For each one, call the Linear connector's `prepare_file_upload` (file name, content type, size), send the file with `curl -X PUT --data-binary @<file>` and the signed headers it returns, verbatim, within 60 s, one file at a time, then paste the returned markdown into the ticket's comment. Never link a local file. Delete `screens/` once posted.

## HUD comparison

`npm run compare -w jarvis-shell -- --mockup <folder>` opens the validated mockup and a HUD demo in the same state, size and theme, writes a side-by-side image for each state under `crates/jarvis-shell/compare/` (not versioned), and prints one line per measured property with the mockup value, HUD value, delta and tolerance. `--mockup` names the folder that contains the mockup's `index.html`, else `HUD_MOCKUP` does, and a relative folder is read from where the command is typed; without either, or when the folder does not hold the mockup, the command says what to pass. Neither the mockup nor a capture is versioned.

The zones and their states are in `crates/jarvis-shell/bench/compare/`, one file per zone. Each state names its mockup script in `bench/compare-mockup.mjs`, its HUD demo or `null` when none exists (reported `sans démo`), with the `click` that opens a window when the demo does not, and its pairs. A pair names the mockup and HUD selectors and the CSS properties compared: positions and sizes to 2 px, colours, strokes and font weights exactly, a displayed text size to 0.1 px, and text exactly. A pair may anchor its geometry to another element, as near the orb.

Options: `--only` takes a zone, `zone/state`, or a comma-separated list of both; `--size` takes `1440x900`, `1920x1080`, `1280x800` and `960x600`; `--theme` takes `dark` and `light`; `--list` prints the zones and their states. The command exits non-zero on a gap beyond tolerance, a missing element, a page error or a state without a demo. It fixes the mockup's clock, `Math.random` and CSS motion, blocks the mockup's network access, and gives the same report on two runs of the same code. It is not run in CI, which has no mockup.

## Models

The models are never committed to git: `models.lock` at the repository root lists them, with the address, size and SHA-256 of each file. The `jarvis-models` tool downloads them and checks them:

```sh
cargo run -p jarvis-models -- list                      # the models of the manifest
cargo run -p jarvis-models -- fetch                     # all but the language models, into <data>/models/
cargo run -p jarvis-models -- fetch silero-vad-v6 nemotron-3.5-asr-streaming-1120ms-int8 --dest /path/to/models
```

Each model goes to `<dest>/<id>/`; a sherpa-onnx archive is unpacked there without its top folder. A model already present is checked and kept; a download cut short is kept and resumes on the next run; a file longer than the manifest says, or with another SHA-256, is refused and deleted, and a resume that fails starts the file over once. Redirects to plain `http` are refused. A download fails after 30 s without connecting or 60 s without a byte received, with no limit on its whole length; it is not tried again by itself: the error names the file, and the next run resumes it. To add a model, take its SHA-256 from the publisher when it gives one (the Hugging Face API's LFS `oid`, a GitHub release asset's `digest`), otherwise from a download, and pin a Hugging Face address to a commit; `jarvis-models`' tests refuse a list that breaks its rules, and the tool itself reads only the manifest built into it.

## Continuous integration

The `CI` workflow in `.github/workflows/ci.yml` runs on every pull request to `main`, every push to `main`, and manually with `workflow_dispatch`. Seven jobs are the required checks on `main`: `Rust`, `Module cycles`, `Frontend`, `Supply chain`, `Tauri build`, and the two Linux jobs described below. macOS is not built ([ADR-0234](decisions/ADR-0234-systems.md)).

| Job | Checks |
|---|---|
| Rust lint | Formatting, unused workspace dependencies, Clippy with warnings denied, the dependencies between the workspace's crates (`check-crate-graph.mjs`), file length (`check-file-length.mjs`), the files agents read (`check-agent-docs.mjs`), documentation and generated protocol files |
| Rust tests | Tests (cargo-nextest), the voice model tests, doctests and generated protocol files |
| Rust | Fails unless `Rust lint` and `Rust tests` both succeeded; the required check of the two |
| Module cycles | Module cycles in every library and binary target (cargo-modules and `check-module-cycles.mjs`), then outside crates in the module that owns them (`check-crate-responsibilities.mjs`) |
| Frontend | `npm ci`, `npm run check`, `npm test -w jarvis-shell` (vitest, then the design tokens' contrast), the tests of the capture bench's list and of the keyboard walk's rules (`npm run test:bench`) and `npm run build` |
| Supply chain | The files agents read (`check-agent-docs.mjs`), the decision records (`check-adr.mjs`) and the British spelling of the prose (`check-spelling.mjs`), all run on documentation-only pull requests too, tests of the CI scripts, Tauri version alignment, pre-releases in Cargo and direct npm dependencies (ADR-0250, ADR-0244), unused dependencies (ADR-0250), and cargo-deny advisories, licences, bans and sources, a crate locked in two series and an exception that no longer matches included |
| Tauri build | `npm run tauri build`, including the NSIS bundle, without link-time optimization |

The workflow pins Node through `.node-version` and third-party actions through full commit SHAs. Rust caches serve the Rust lint, Rust tests, Module cycles and Tauri build jobs on every system and are saved only on `main`; a superseded entry stays until GitHub [evicts it](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#usage-limits-and-eviction-policy), past 10 GB, by last access date; the Supply chain job has no Cargo cache, and the npm cache stays enabled on the Frontend, Tauri build and Release profile jobs only. The tests run with cargo-nextest (installed by `taiki-e/install-action` at a pinned version), which does not run doctests, so a separate `cargo test --doc` step runs them. The generated-file check fails on both modified and untracked files; run `cargo nextest run --workspace --all-features` and commit the result if it fails. The unused workspace dependency check appends `[workspace.lints.cargo] unused_workspace_dependencies = "deny"` to `Cargo.toml` for one `cargo fetch --locked --target x86_64-pc-windows-msvc`, then restores the file, so the table is never committed.

Both Tauri build jobs set `CARGO_PROFILE_RELEASE_LTO=false` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, on pull requests and `main` alike, so that `main` saves the cache pull requests read. The release workflow sets neither. The `Release profile` jobs (Windows and Linux) build the shipped and offered plugins and the application, without the installer, with `[profile.release]` as it is. They run on `main` only (pushes and manual runs), are not required checks and have no Rust cache; a failure turns `main`'s run red, so that commit cannot be released.

The Linux jobs (`Rust (Linux)`, `Tauri build (Linux)`) run Clippy, the tests and the documentation on `ubuntu-latest` (formatting is checked once, by the Windows job) and build a development package (deb), published as a workflow artifact; a missing package fails the job. `Rust (Linux)` ends by building each crate that declares a feature with each of them alone (`check-features.mjs`, ADR-0250). These packages are unsigned and for development only. Both jobs are required checks.

The `Coverage` job runs on pushes to `main` and manual `workflow_dispatch` runs (not on pull requests, [ADR-0250](decisions/ADR-0250-development-and-ci.md)), without the change detector. It runs the tests under [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) on `ubuntu-latest`, where the tool is best supported and the runner is the fastest; the few Windows-only modules are therefore not measured, nor are the doctests (cargo-llvm-cov needs nightly for them). It writes the total line coverage and the per-file table in the run's summary (the "Summary" page of the run) and uploads the HTML report and `lcov.info` as the `coverage` artifact. It is **informative only**: no threshold, `continue-on-error`, never a required check. It has no Rust cache: its instrumented build shares nothing with the other jobs. It runs the tests with nextest (`cargo llvm-cov nextest`), as the Rust jobs do.

Each job except `Rust` (the gate), `Coverage` and `Release profile` starts by running the change detector `.github/scripts/ci-changes.mjs` (through the composite action `.github/actions/detect`; tested with `node --test .github/scripts/ci-changes.test.mjs`), which outputs a single `code` flag (`false` when a pull request changes only documentation or agent files, `true` otherwise). On a pull request it classifies the paths of the merge commit that `actions/checkout` leaves at HEAD; on a push to `main` and on `workflow_dispatch` it outputs `code=true`. Code steps are skipped by an `if` on `outputs.code`, while `Supply chain` still runs `check-agent-docs.mjs`, `check-adr.mjs` and `check-spelling.mjs` unconditionally; the job names — and therefore the required checks on `main` — never change, so every required job reports a status and never stays pending. The detector is fail-open: a Git error, an empty diff, a stale checkout or any unknown path outputs `code=true`, and a failure to write its output fails the step instead of running with every code step skipped.

Every job that compiles `jarvis-voice` (Rust lint, Rust tests, Rust (Linux), Module cycles, Tauri build on Windows and Linux, Release profile on both, Coverage) first runs the composite action `.github/actions/sherpa-onnx`: it restores the extracted sherpa-onnx libraries and the voice test files from their own cache entry, runs `.github/scripts/sherpa-onnx.mjs` (tested with `node --test .github/scripts/sherpa-onnx.test.mjs`), which downloads and checks by SHA-256 what is missing, and sets `SHERPA_ONNX_LIB_DIR`, `JARVIS_TEST_SILERO_VAD` and `JARVIS_TEST_SPEECH_WAV`. Without `SHERPA_ONNX_LIB_DIR`, the build script would download unchecked libraries into `target/`, and rust-cache, which deletes the files of unknown `target/` folders but keeps the folders, would restore an empty `lib/` folder that breaks the next link. The cache key is the hash of the scripts and their release data (the pinned version and digests), so a new entry is saved only when the sherpa-onnx release or the test files change, and only on `main`, like the Rust caches. An entry takes 117 MB on Windows and 28 MB on Linux. `Rust tests` and `Rust (Linux)` then run the voice model tests (`cargo nextest run -p jarvis-voice --run-ignored only`), all but the speech recognition model's (`stt_model`), which run locally only.

The dependency policy is in `deny.toml`. Tauri version alignment is defined by [ADR-0250](decisions/ADR-0250-development-and-ci.md) and checked by `.github/scripts/check-tauri-versions.mjs`; run its tests with `node --test .github/scripts/check-tauri-versions.test.mjs`.

Dependency updates are proposed by Renovate, configured in `.github/renovate.json`: one pull request per update for Cargo, npm and the GitHub Actions (SHA and version comment updated together), one `tauri` pull request for the Tauri crates and npm packages, and a weekly lockfile maintenance pull request. npm ranges are raised with each update (`^2` becomes `^2.13.0`), and TypeScript stays below 7 (ADR-0250). Renovate proposes stable releases only and merges nothing: review and merge its pull requests like any other once the required checks pass. Its "Dependency Dashboard" issue lists the pending updates. Renovate runs through the Mend Renovate GitHub App, which a repository owner installs once (`https://github.com/apps/renovate`, only this repository). To check a configuration change locally: `npx --package renovate -- renovate-config-validator --strict` (it finds `.github/renovate.json`).

## Cutting a release

A release is a tag on a commit of `main`, on one of two channels: beta and live. `.github/workflows/release.yml` builds the Windows installer (NSIS) and the Linux AppImage, signs the update artifacts and names the update file of its channel; nothing else starts it.

- `vX.Y.Z` is the live channel. It prepares a **draft** GitHub Release with `latest.json`, which a live build reads from `releases/latest/download/latest.json`; the Release stays a draft until the release approver reads its notes and publishes it.
- `vX.Y.Z-beta.N` is the beta channel. Its Release publishes at once as a **prerelease**, and after both systems have built, its `latest.json` is copied to a fixed `beta` Release as `latest-beta.json`. A beta build reads that file first, then `latest.json`, so it receives the beta's and the live releases.

Once, by the repository owner: generate the update key with `npx tauri signer generate -w ~/.tauri/jarvis.key` and keep an offline copy of the key and its password (without them no installed copy can be updated); create the `release` environment (Settings, Environments) with the owner as required reviewer and deployments limited to `v*` tags; add its secrets `TAURI_SIGNING_PRIVATE_KEY` (the file's content) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; add the repository variable `TAURI_UPDATER_PUBKEY` (the content of `jarvis.key.pub`, not a secret). The workflow stops at once, saying what is missing, if one of them is not set.

For Google (Calendar, Gmail, Drive, Docs, Sheets, Slides), once too: create Jarvis's Google client ([steps](research/connections.md), [ADR-0238](decisions/ADR-0238-connections.md)) and add the repository secrets `JARVIS_GOOGLE_CLIENT_ID` and `JARVIS_GOOGLE_CLIENT_SECRET` (the repository's, not the `release` environment's: the build job reads them before the approval). Never write them in a file of the repository. The staging substitutes the public client id into the `jarvis.google` manifest; the release build compiles the secret into the official `jarvis-plugins` build as `JARVIS_OFFICIAL_OAUTH_CLIENTS` and applies it only to the compiled client id and token address. Without them the build works, and leaves the `jarvis.google` plugin out of the bundle.

For Outlook, once too: register Jarvis in Microsoft Entra ([ADR-0238](decisions/ADR-0238-connections.md)): accounts "Any Entra ID tenant + personal Microsoft accounts", platform "Mobile and desktop applications" with the redirect `http://localhost/callback`, no secret, delegated Graph permissions `User.Read`, `Mail.ReadWrite`, `Mail.Send` and `Calendars.ReadWrite`; then add its application id as the repository secret `JARVIS_MICROSOFT_CLIENT_ID`; the stages substitute it into the `jarvis.outlook` manifest. Without it the build works, and leaves the plugin out of the bundle.

For each release:

1. Set `version` in `[workspace.package]` of `Cargo.toml` (the app's only version; `tauri.conf.json` has none): `0.1.0` for the live channel, `0.1.0-beta.1` for a beta. Add its section to [`RELEASE_NOTES.md`](../RELEASE_NOTES.md), headed by the version (`## 0.1.0-beta.1`): what changes for the people who use Jarvis, in English, without ticket or pull request numbers. The section is the Release's body and the notes the app shows after the update; a tag without one stops the release before the build. Merge it, and wait for the CI.
2. Tag that commit and push the tag: `git tag v0.1.0` (live) or `git tag v0.1.0-beta.1` (beta), then `git push origin <tag>`. The tag must be on `main`, its commit must have a passing `ci.yml` push run on `main` (checked by `.github/scripts/release-ci.mjs`; if CI is still running, failed or was cancelled, wait for or re-run CI, then re-run the release workflow), and the tag must be the version exactly (`node .github/scripts/check-release-version.mjs <tag>` checks it locally). The workflow speaks the voices' samples once (`.github/workflows/voice-samples.yml`), then builds and verifies Windows and Linux in parallel before waiting for approval.
3. Approve the single `publish` job in the `release` environment. It signs both verified installers (`tauri signer sign --app-version`), publishes the Release with both platforms in `latest.json` (`.github/scripts/release-updater-json.mjs`), and updates `latest-beta.json` on the `beta` Release for beta tags.
4. Live: open the draft Release, read the notes and the list of files (`*-setup.exe`, `.AppImage`, their `.sig` and `latest.json`), then publish it. Until then installed copies see no update. Beta: the Release is already published as a prerelease and the beta channel already points at it. A mistake cannot be rolled back: publish a following version that fixes it.

The Windows installer is not Authenticode-signed yet, so SmartScreen warns on each version. Tests of the CI guard, version, channel, notes and updater manifest checks: `node --test .github/scripts/release-ci.test.mjs`, `node --test .github/scripts/check-release-version.test.mjs`, `node --test .github/scripts/release-channel.test.mjs`, `node --test .github/scripts/release-notes.test.mjs` and `node --test .github/scripts/release-updater-json.test.mjs`; `node .github/scripts/release-notes.mjs <tag>` prints a version's notes locally.

## Publishing the plugins

The plugins are published apart from the application ([ADR-0249](decisions/ADR-0249-distribution.md)): `.github/workflows/plugins-release.yml` packages every plugin of `SHIPPED` and `OFFERED` (`.github/scripts/plugins-bundle/shipped.mjs`), signs their list with the update key and uploads both to the fixed `plugins` prerelease. It never touches `latest.json` or `latest-beta.json`.

Once, by the repository owner: in the `release` environment (Settings, Environments), add the tag rule `plugins-v*` beside `v*`, else the `publish` job is refused. No new secret or variable.

For each publication:

1. Raise `version` in the manifest of each plugin whose folder changed, and merge. To stop offering a dangerous version, add `{ id, version }` to `WITHDRAWN` and raise the plugin's version or hold it back.
2. Tag the commit of `main` (after its `ci.yml` push run on `main` succeeds, checked by `.github/scripts/release-ci.mjs`) and push the tag: `git tag plugins-v1`, then `git push origin plugins-v1`. The tag's number is only a name; the list's own number follows the published one.
3. Approve the `publish` job in the `release` environment. It stops when a plugin changed under the same version, when a folder or an identifier changed alone, when the tag does not contain the commit of the published list, or when the private key does not match `TAURI_UPDATER_PUBKEY`.

`plugins.json` is the current list; each one is also kept as `plugins-<number>.json`. Keep them: without the latest ones the numbers go back, which installed copies will refuse, and with none left the publication stops until they are put back. The CI of every pull request that builds the application packages the plugins and checks their list with a throwaway key.

## Code conventions

The rules for agents (and for people) are not in this page: the root [AGENTS.md](../AGENTS.md) holds the checks, commands and git workflow, and indexes the rules by zone and theme ([docs/rules/](rules/), a crate's own `AGENTS.md`; [ADR-0250](decisions/ADR-0250-development-and-ci.md)). The short list below is the part every crate shares.

- Dependencies and lints are declared once in the root `Cargo.toml`. Each crate inherits them with `workspace = true`.
- Clippy `all` and `pedantic` are on. `unwrap()`, `expect()`, `dbg!` and `print*!` are warned outside tests.
- A lint is silenced only with `#[expect(…, reason = "...")]`, never `#[allow]` (clippy `allow_attributes`): an expectation that no longer holds fails the build.
- Every public item is documented (`missing_docs`). Public functions returning `Result` or able to panic have `# Errors` / `# Panics` sections (clippy `missing_errors_doc`, `missing_panics_doc`).
- Errors: `thiserror` in libraries, `anyhow` in binaries. Logging through `tracing`.
- Line endings are LF everywhere (`.gitattributes`).

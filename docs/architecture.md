# Architecture

This page describes how Jarvis fits together. Each part says whether it is **built** or **planned**.
The detailed requirements live in the project specification ("Jarvis — Cahier des charges", referred to as the *spec*, with its section numbers). The Linear tickets (team JAR) are the most up-to-date plan: when they differ from the spec, the tickets win.

Last updated: 2026-12-04, after JAR-60.

## Overview

One desktop application, `jarvis-shell` (Tauri 2), for Windows (the reference platform), with Linux and macOS being ported ([ADR-0014](decisions/ADR-0014-windows-linux-macos.md)), holds the core, the voice chain and the HUD. Next to it run only:

- **llama-server** (llama.cpp), which serves the local model over HTTP ([ADR-0002](decisions/ADR-0002-llama-server-separate-process.md));
- the **plugin servers**, built-in MCP servers launched as child processes ([ADR-0004](decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).

```mermaid
flowchart LR
    subgraph app["jarvis-shell (one process)"]
        HUD["HUD (webview)"]
        Core["jarvis-core"]
        Voice["jarvis-voice"]
    end
    CLI["jarvis CLI"] -- "named pipe" --> Core
    HUD -- "Tauri IPC" --> Core
    Voice -- "tokio channels" --> Core
    Core -- "HTTP 127.0.0.1" --> LLM["llama-server"]
    Core -- "MCP over stdio" --> Plugins["plugin servers"]
```

Design principles (spec §5):

1. **Minimal core.** Orchestration, agent engine, permissions and plugin hosting only. No business features in the core.
2. **Depend on interfaces.** The core talks to the engine, the voice, the model server and the model through the `Engine`, `VoiceLink`, `ModelServer` and `ChatModel` traits, so each implementation can be replaced. `jarvis-core` depends on `jarvis-protocol` only, never on `jarvis-model` ([ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md)).
3. **Process isolation.** The model and the plugins run in separate processes: a crash in one does not stop the others.
4. **Few checks, well placed.** Every tool call goes through the PermissionGate ([ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md)).
5. **Local by default.** No online model. Only web search, updates, mail and agenda reach the internet.
6. **Events rather than calls.** The core publishes typed events; the HUD and the plugins subscribe.

## Crates

9 crates today, in `crates/` (layout set by JAR-1, `jarvis-storage` added by JAR-4, `jarvis-model` by JAR-5, `jarvis-models` by JAR-82, `jarvis-bench` by JAR-83):

| Crate | Kind | Role | Status |
|---|---|---|---|
| `jarvis-protocol` | lib | Shared types, events and traits (`Engine`, `VoiceLink`, `ModelServer`, `ChatModel`) and mocks. Source of the TypeScript bindings | Built (JAR-2). Mocks behind the `mock` feature |
| `jarvis-core` | lib | Orchestrator, session manager, event bus, agent loop, sentence splitter, tool registry, permission gate, plugin host, model profiles, memory | Orchestrator and event bus (JAR-47), agent loop (JAR-46), sentence splitter (JAR-45), `ProfileManager` (JAR-43), permission gate (JAR-8) and `SessionManager` (JAR-9) built. Content: JAR-7 and JAR-10 |
| `jarvis-storage` | lib | Data folder, `config.toml` and `permissions.toml`, SQLite database of sessions, turns and memory, secrets in the system credential store, the application's logs | Built (JAR-4; Linux and macOS stores by JAR-39; logs by JAR-60; `HistoryStore`, the sessions' port adapter, by JAR-9) |
| `jarvis-model` | lib | `LlamaServerManager`: starts, watches and restarts the local llama-server ([ADR-0013](decisions/ADR-0013-model-server-supervision.md)). `LlamaClient`: streamed chat requests to it; `LocalModel`: both behind the `ChatModel` trait | Built (JAR-5, JAR-44) |
| `jarvis-models` | lib and bin `jarvis-models` | The model manifest `models.lock` (address, size, SHA-256 of each file, the language of a voice) and, behind the default feature `download`, the checked, resumable download of the models into `<data>/models/<id>/`; the `jarvis-models` development tool fetches them for the benches and the CI | Built (JAR-82). The first-run download reuses it: JAR-37 |
| `jarvis-voice` | lib | Audio capture, wake word, VAD, speech recognition, synthesis, listening states | Silero VAD through sherpa-onnx, linked statically, built (JAR-81, [ADR-0025](decisions/ADR-0025-sherpa-onnx-static-libraries.md)); microphone capture and sound levels built (JAR-92); the sentence queue of speech synthesis and its stop built (JAR-100, JAR-101); the `SttEngine` port and its sherpa-onnx `StreamingTransducer` built (JAR-85); the speech engine, its voices from `models.lock` and the voice threads' priority built (JAR-99); Nemotron loaded from the models folder with ADR-0034's settings on a raised thread, a reset at the start of an utterance, and a scripted engine for the chain's tests (feature `mock`) built (JAR-96); the `Endpointer`, which ends an utterance 800 ms after the speech detector's end of speech (a shorter pause does not end it, the recognizer's own segments are joined), drops one without text after 2.4 s, sends one longer than 20 s as it is, flushes the recognizer and gives `voice.final` with the text, its language (the model's, else read from the text by `whatlang`, else the user's) and the instant speech ended, built (JAR-97). The rest: JAR-12 to JAR-16 |
| `jarvis-cli` | bin `jarvis` | Command-line client (`jarvis status`, `jarvis ask …`) over a Windows named pipe; the Linux and macOS transport is decided by JAR-11 | Built, prints its version. Content: JAR-11 |
| `jarvis-bench` | lib and bin `jarvis-bench` | Voice benches, a development tool outside the application: replays 16 kHz WAV files into an engine at microphone pace or faster, and measures word error rate, delays of the partial and final text, real-time factor, CPU and memory, at rest or under `stress-ng --cpu N`; speaks answers through the sentence queue and measures the first sound, the gaps between sentences and the real-time factor of a voice; reads speech and noise through a speech detection model and measures its starts, ends, misses and triggers (`vad`); runs the voice chain prototype on a machine without a sound device (`chain`): a recording played at a sound card's pace through `AudioCapture`, Silero and sherpa-onnx's keyword spotter, and the CPU they take at rest; answers stopped through the `Speaker` into a paced loudspeaker, and the delay to the last sample heard; Markdown and JSON reports. A small Piper-synthesized corpus for CI in `corpus/ci`, French and English answers in `corpus/tts`; `corpus/compact.py` builds a one-voice corpus from two-track meeting recordings | Built with a fake engine (JAR-83). Speech synthesis built with Pocket TTS and Supertonic 3 through sherpa-onnx (JAR-86). Speech detection built with Silero through `jarvis-voice` and TEN VAD as a reference (JAR-84). Speech recognition built (JAR-85): sherpa-onnx streaming transducers through `jarvis-voice`, and Parakeet and Canary in a sliding window cut by the `SpeechDetector`. Voice chain prototype built (JAR-87): idle CPU and voice stop |
| `jarvis-shell` | Tauri app | The application binary and the HUD frontend (`crates/jarvis-shell/`, Rust side in `src-tauri/`); the composition root that assembles Jarvis | Built: assembles Jarvis and opens an empty window (JAR-62) |

The spec also lists `jarvis-update` (updates and model sync) as a separate crate. It does not exist yet: where `UpdateManager` lives is decided in JAR-36.

## Continuous integration

Status: **built** (JAR-3, cache policy and change detection by JAR-40, Linux and macOS jobs by JAR-39, required since JAR-50, coverage by JAR-57, nextest by JAR-56). The `CI` workflow runs for pull requests to `main`, pushes to `main`, and manual runs. Nine jobs are the required checks on `main`: on Windows, Rust quality and generated protocol files, the frontend, Rust 1.92, dependency policy and Tauri versions, and the complete Tauri/NSIS build; on Linux and macOS (`Rust (Linux)`, `Rust (macOS)`, `Tauri build (Linux)`, `Tauri build (macOS)`), Clippy, the tests and the documentation, and a development package per system (deb, dmg) as workflow artifacts ([ADR-0014](decisions/ADR-0014-windows-linux-macos.md)). A non-blocking `Coverage` job measures the tests' line coverage with cargo-llvm-cov on Linux and publishes it in the run's summary and as an HTML and lcov artifact; it is informative only, with no threshold, and never a required check. Third-party actions are pinned by commit SHA. Each job starts with the in-repo change detector `.github/scripts/ci-changes.mjs` (fail-open, tested with node:test), which skips the business steps a change does not need; the required job names never change. Rust caches serve the Rust, MSRV and Tauri build jobs on every system (not the coverage job) and are saved only on `main`; the `Cache cleanup` workflow deletes the entries a newer one supersedes after each run on `main`, to stay under GitHub's 10 GB limit (JAR-50); the Supply chain job has no Cargo cache, and the npm cache stays enabled on the Frontend and Tauri build jobs only. The tests run with cargo-nextest (`.config/nextest.toml`: 30 s per test, 150 s for the ignored real llama-server test, a flaky test fails the run, JAR-56, JAR-72), and the doctests with `cargo test --doc`. `deny.toml` defines the allowed dependency licenses and sources; [ADR-0011](decisions/ADR-0011-tauri-version-alignment.md) defines Tauri version alignment. Renovate proposes the dependency updates for Cargo, npm and GitHub Actions, with the Tauri crates and npm packages in one pull request (JAR-53, [ADR-0019](decisions/ADR-0019-renovate-dependency-updates.md)); it needs the Mend Renovate GitHub App installed on the repository. It runs on Monday mornings, groups the minor and patch updates in one pull request, waits 3 days after a release, rebases only on a conflict, holds back versions that need a newer Rust than the MSRV, and still proposes a security fix at any time ([ADR-0021](decisions/ADR-0021-quieter-renovate.md)).

## Internal protocol (spec §6.7)

Status: **built** in `jarvis-protocol` (JAR-2). Protocol version 8 (JAR-4 moved `ModelProfile` and `PermissionRule` to `camelCase`; JAR-64 made `turn.submit` carry only text; JAR-69 made `history.list` page with a cursor; JAR-105 split the listening delays of `CoreSettings` and added `voiceOutput`; JAR-109 added the shortcuts' keys, `shortcut.list` / `set` and `shortcuts.state`; JAR-115 added `turn.working`; JAR-9 added the `history_unavailable` error).

Types are defined once in Rust (serde) and generated in TypeScript for the HUD in `crates/jarvis-shell/src/lib/protocol/` by `cargo test` ([ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md)).
On the wire: messages are tagged with `type` (the names below), other enums are `snake_case` strings, fields are `camelCase` everywhere, in `config.toml`, `permissions.toml` and the plugin manifest too (checked when `jarvis-protocol` builds); identifiers are strings.
Plugin manifests (`jarvis-plugin.toml`) are parsed and validated by `PluginManifest::from_toml` (plugin API line `1`).
Design and gaps with the spec: the JAR-2 design document in Linear.
The named pipe carries one `PipeFrame` per line (`hello`, `request {id, command}`, `reply {id, outcome}`, `event`); both sides first send `hello` and the core refuses another version.
`turn.submit { text }` carries only typed text: the core builds the other `UserInput` sources itself (voice from `voice.final`, action from `tool.run`, notice from a plugin or Jarvis), so the HUD or the CLI cannot pass a request off as a plugin's or as Jarvis's own words. Commands, `UserInput` and `PipeFrame` refuse unknown fields ([ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md) §6).
Any change to a serialized type bumps `PROTOCOL_VERSION`; the HUD ignores event types it does not know.
Scripted event streams for working on the HUD without the core are written by `cargo test` to `crates/jarvis-shell/src/lib/protocol/fixtures/`.

| Channel | Transport | Content |
|---|---|---|
| Voice ↔ core | tokio channels | `voice.*` events, `tts.*` commands |
| HUD ↔ core | Tauri IPC | Events; commands `status`, `turn.submit`, `turn.interrupt`, `tool.run`, `permission.decide`, `speech.stop`, `permission.settings` / `update`, `profile.list` / `select`, `plugin.list` / `enable` / `disable` / `settings` / `configure`, `theme.select`, `notice.dismiss`, `settings.get` / `update`, `audio.devices`, `update.check` / `install`, `hud.visibility`, `listen.wake` / `pause` / `stop`, `voice.set_mode` / `ptt` / `output`, `history.list` / `get`, `memory.list` / `forget` / `clear`, `shortcut.list` / `set` |
| Core → llama-server | HTTP on 127.0.0.1 | OpenAI-compatible chat (`/v1/chat/completions`, streamed), health (`/health`) |
| Core ↔ plugins | MCP over stdio | Plugin tools, called by the agent loop |
| HUD ↔ plugin widgets | `postMessage` | Events allowed by the plugin manifest |
| CLI → core | Windows named pipe | Same commands as the HUD |

Events published by the core: `turn.started`, `turn.delta`, `turn.working`, `tool.plan`, `tool.call`, `tool.progress`, `tool.result`, `permission.request`, `permission.decision`, `turn.ended`, `speech.state`, `listen.state`, `telemetry.tick`, `plugin.state`, `model.health`, `profile.changed`, `voice.output`, `theme.changed`, `notice`, `notice.closed`, `settings.changed`, `update.state`, `voice.health`, `voice.level`, `ui.show`, `shortcuts.state`. Voice events: `voice.wake`, `voice.speech_start`, `voice.final` (text, language, end of speech), `voice.bargein`, `tts.started`, `tts.ended`, `voice.health`; sound levels through a latest-value channel (`levels()`). Voice commands: `tts.speak(text, turn_id, lang)`, `tts.stop()`, `voice.set_mode(listen | muted | ptt)`, plus `configure(settings)`, `input_devices()`, `report_levels(on)`.
Every event carries the `turn_id` and a monotonic timestamp, so logs from all components can be joined.

Main domain types (spec §7): `Session`, `Turn`, `ToolCall`, `TurnStatus` (running, waiting for permission, done, interrupted, failed), `ListenState` (idle, active, paused), `Decision` (allow, deny, ask), `ValidationMode` (off, sensitive, actions, all), `ToolPlan`, `MemoryItem`, `ModelProfile`, `PluginManifest`.

## A turn

Status: **built** in `jarvis-core` (`Orchestrator`, `EventBus`, JAR-47; [ADR-0016](decisions/ADR-0016-orchestrator-and-event-bus.md); the bus bounded to 1,024 events, [ADR-0027](decisions/ADR-0027-bounded-event-bus.md)), with the voice's events (`voice.final`, stop, barge-in, `tts.*`) and the turn, speech and profile commands wired, the sessions recorded by the `SessionManager` (JAR-9, [ADR-0036](decisions/ADR-0036-session-manager.md)) and the permission gate built (JAR-8, [ADR-0024](decisions/ADR-0024-permission-gate.md)). The real loop is interrupted within 200 ms in `tests/orchestrator.rs`.

1. A final utterance (`voice.final`) or typed input creates a `Turn`; `turn.started` is published.
2. Plugins subscribed to `turn.before` may add context (read-only).
3. The engine streams `text_delta`, `tool_use`, `tool_progress`, `tool_result` and `done`.
4. The tool calls of one model response go to the PermissionGate together, as a plan. When a call changes something or needs validation, Jarvis first says what it is about to do: `tool.plan` carries "Je vais …", shown and spoken when the voice is on. Then either nothing needs validation and the calls run, or, when the user's validation mode asks for it, `permission.request` asks "Je continue ?" and the turn waits. The user answers by voice or by text: "oui" / "non" said or typed, the card's buttons, or the CLI; they may refuse some calls of the plan.
5. Text deltas go to the HUD and to the sentence splitter, which sends one sentence at a time to `tts.speak`. A turn that takes time is announced (JAR-115, built, [ADR-0031](decisions/ADR-0031-wait-announcement.md)): with no text for 1.5 s, or as soon as a tool is called or a plan announced, `turn.working` puts the orb in « je m'en occupe » without a word, until the next `turn.delta`; with still no answer 6 s after the start, a spoken notice says it once. Never over an answer under way, after a plan (« Je vais … »), or once `speech.stop` silenced the turn; the timers end with the turn, interrupted or not.
6. Barge-in, "stop", `turn.interrupt` or a new request: the model request, the running tools and the speech stop, the turn ends as interrupted within 200 ms (spec §6.2) with its partial answer kept, open cards close, and a new request starts the next turn in the same session. `speech.stop` only silences the current answer.
7. `turn.ended` carries the latency measures; the turn is recorded (JAR-9, built).

Sessions (JAR-9, built, [ADR-0036](decisions/ADR-0036-session-manager.md)): the orchestrator keeps the open session, its turns shared with the engine as `Arc<Turn>` (`TurnContext::history`, the turns before the current one, never copied). The `SessionManager` records each turn when it ends, and again when its first word is heard after its end, through the `SessionStore` port, which `jarvis-storage`'s `HistoryStore` implements over `jarvis.db`: one turn per write (`INSERT … ON CONFLICT DO UPDATE`), never the whole session; the writes run on the blocking pool, in order, one waiting per turn at most, so a slow database never delays a turn, its interruption or the voice, and a failed write is logged while the turn stays in memory. `listen.pause` keeps the session (EF-26): the next request continues it. `listen.stop` closes it (EF-27): the running turn is interrupted and recorded, and a new session opens for the next request; the end of Jarvis closes it too and waits for the last writes. `history.list` (page size 1 to 100) and `history.get` (the open session with its running turn, or a recorded one) read the history; a database that cannot be read answers `history_unavailable`. No summary is made at the close: the spec's summary is the history's beyond the context budget (§6.2, §6.3), not built yet, and extracting memories at the close is JAR-10's.

Direct commands (JAR-113, built): `DirectCommand::recognize` reads a final utterance that is nothing but a command, in French or English, whatever its case, punctuation, apostrophes and a « Jarvis » before or after it: interrupt (« stop », « tais-toi », « attends »), close the follow-up window (« merci », « c'est bon », « thanks »), pause, end the session (« arrête d'écouter », « au revoir », « goodbye »), repeat, shorter, and yes / no. Anything longer goes to the model (« stop, en fait cherche-moi… »). Only the interrupt is run today, without asking the model; the others still go to the model until the listening states (JAR-106), the follow-up window (JAR-107) and the commands' actions (JAR-114) are built.

## Agent loop

Status: **built** (JAR-44 chat client, JAR-45 sentence splitter, JAR-46 loop, JAR-47 orchestrator and event bus). Custom loop in Rust behind the `Engine` trait ([ADR-0003](decisions/ADR-0003-custom-agent-loop.md)); its ports and guards: [ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md).

`AgentLoop` (`jarvis-core`, module `agent`) runs a turn: system prompt and conversation (`agent/prompt.rs`), the model's answer streamed through `ChatModel`, its tool calls checked (`agent/calls.rs`), reviewed together by the `PlanGate` (JAR-8) and run in order by the `ToolExecutor` (JAR-7), skills read with `load_skill` from memory (`agent/skills.rs`: the application reads a plugin's `skills/` folder with `jarvis_storage::skills::read` and gives them as `SkillDoc`s when it enables the plugin, JAR-61, [ADR-0023](decisions/ADR-0023-core-without-system-access.md)). Both ports are traits in `agent/ports.rs`, implemented later by the core's tool registry and permission gate; the loop is tested with doubles and the protocol's `MockChatModel`. A turn's events reach the orchestrator through a channel of 32 (`ENGINE_EVENTS_KEPT`): the loop waits while it is full, and a cancel still stops it within 200 ms ([ADR-0029](decisions/ADR-0029-bounded-engine-queues.md)). The loop keeps the tools whose results, text from outside, the model read in the turn, and each plan carries them (`untrustedSources`) so the card warns ([ADR-0030](decisions/ADR-0030-untrusted-sources-on-the-card.md)).

The chat client, `LlamaClient` in `jarvis-model`, sends `/v1/chat/completions` with `stream: true`, the API key as a bearer token, `stream_options.include_usage`, thinking on or off through `chat_template_kwargs.enable_thinking`, and, when tools are sent, `parallel_tool_calls` (the calls of one answer form one plan). Images go as `image_url` data URIs. It streams text and thinking, rebuilds tool calls from their pieces, and ends with the finish reason, the tool calls with their arguments as raw text (the loop parses them and retries a malformed call once), and the token counts and speed. Dropping the stream closes the request.

The `SentenceSplitter` in `jarvis-core` groups the answer's text deltas into sentences for `tts.speak` (EF-04): a sentence ends at `.`, `!`, `?` or `…` (or a run of them) with its closing quotes once whitespace follows, or at a line break so list items are spoken one by one; numbers, addresses, French and English abbreviations, initials and list numbers do not end one. It releases a sentence as soon as the next character arrives, so it adds no other wait before the first word (ENF-01).

| Setting | Value (spec §6.2) |
|---|---|
| Max steps per turn | 12, then Jarvis says what it did and what is left |
| Tool timeout | 30 s |
| Malformed tool call | Error sent back to the model, one retry |
| Model "thinking" mode | Off by default (voice latency), can be enabled |
| System prompt | ≤ 2,000 tokens, the core's own text checked by a unit test (JAR-116), what plugins add not bounded yet; skills listed by name, loaded on demand with `load_skill`; asks for short spoken answers in the turn's language (`agent/prompt.rs`) |
| History | Summarized beyond 24,000 tokens |
| Interruption | Cancellation token stops the model request and running tools (MCP `notifications/cancelled`); `turn.ended` within 200 ms (spec §6.2) |
| Validation | Per plan (one model response); mode `off`, `sensitive` (default), `actions` or `all`; a protected folder asked in every mode, for that access only; the data folder and the user's forbidden folders refused |

## Model server

Status: **built** in `jarvis-model` (JAR-5) for starting and supervising the server ([ADR-0013](decisions/ADR-0013-model-server-supervision.md)); profile switching is built in `jarvis-core` (`ProfileManager`, JAR-43, [ADR-0018](decisions/ADR-0018-profile-manager.md)), the active profile kept in `config.toml` through `ConfigStore`; the chat client is `LlamaClient` (JAR-44). Model choices from spec §6.3, to be confirmed by the S1 spike (JAR-41).

| Setting | Value |
|---|---|
| Server | llama-server, started and supervised by `LlamaServerManager` (`ModelServer` trait), listening on 127.0.0.1 only, `--jinja`, no web UI |
| Binary | Given to the manager by the shell: `llama-server` next to the Jarvis executable, where Tauri puts a sidecar (shipped by JAR-35), or `JARVIS_LLAMA_SERVER` in a development build (JAR-62) |
| Model | Qwen3.8-27B GGUF, Q3_K_M (Q4_K_M to compare); files named in the profile, inside `<data>/models/` |
| Vision | The model's `mmproj` projector, used for screen captures (no separate OCR) |
| Context | 32,768 tokens |
| KV cache | `q8_0`, flash attention on |
| GPU layers | llama-server defaults (`-ngl auto`, `--fit on`): all on the GPU when they fit, partial offload otherwise |
| Access | A random API key per launch, through `LLAMA_API_KEY`, never on the command line, on disk or in logs |
| Start | Ready when `/health` answers 200, within 120 s (spec target: cold start under 60 s) |
| Supervision | `/health` every 10 s; 3 failed checks in a row or a process exit: restart; 3 restarts, then `down`; the count starts again after 10 min without trouble |
| Output | Read so the pipes never fill, never logged; the last error line ends the `down` reason shown in the HUD, the logs get only the exit status (ADR-0013) |
| Process | Through `process-wrap` ([ADR-0017](decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md)). Windows: a job object; llama-server and what it starts die with Jarvis, even a crashed one; no console window. Linux: its own process group, killed on drop or `kill`, and right after llama-server exits, so nothing it started outlives it; the kernel kills llama-server when Jarvis dies, even crashed (`PR_SET_PDEATHSIG`, set from a starting thread that lives as long as Jarvis). macOS: its own process group, killed as on Linux; after a killed or crashed Jarvis, llama-server keeps running, and its memory, until killed by hand. No console window to hide on Linux and macOS (JAR-49, [ADR-0020](decisions/ADR-0020-llama-server-kill-on-linux-and-macos.md)) |
| Profiles | Standard and light (GPU under 16 GB), switchable without restart (JAR-43) |

## Start of Jarvis

Status: **built** in `jarvis-shell` (`Jarvis::assemble`, JAR-62, [ADR-0022](decisions/ADR-0022-composition-root.md)). The shell is the composition root: it reads the configuration and the storage, builds the model server, and plugs the adapters into the core's ports.

1. The logs start, then Jarvis is assembled. A required service that is missing stops the start, with a message that names it (shown in a message box, JAR-68): the data folder, `config.toml`, `permissions.toml` when it exists (the spec's defaults before), `jarvis.db` (opened and migrated), the llama-server program, a model profile and its files in `<data>/models/`, and the system time zone.
2. The window opens at once. In the background, the orchestrator follows the model server's health, then the model starts on the active profile (`starting`, then `ready`); a typed request is refused (`model_unavailable`) until it is ready.
3. The shell also gives the core what it would otherwise read from the system (JAR-61, [ADR-0023](decisions/ADR-0023-core-without-system-access.md)): the wall clock (`SystemClock`, behind the core's `Clock` port), the system's name for the prompt (`OrchestratorConfig::os`) and its time zone. The core reads no file, no clock and no system name.
4. The global shortcuts are registered (JAR-108, built): Ctrl+Space sends `listen.wake` (EF-01), Ctrl+Shift+P `listen.pause` (EF-26), Ctrl+Shift+S `listen.stop` (EF-27), to the orchestrator, which passes the listening state to the voice, keeps the session on a pause and closes it on a stop (JAR-9); the listening state machine (JAR-106) will stand between. The shell decides nothing. `tauri-plugin-global-shortcut` registers them from Rust behind the shell's `GlobalKeys` trait, so the capabilities grant the HUD no permission and there is no npm package. A Wayland session gives no global shortcut to an application (`global-hotkey` speaks X11 only, and fails silently without it), so the shell does not register them there, nor without an X server (`DISPLAY`), and logs it; the commands reach the orchestrator in the order pressed, at most 1,024 waiting (a press past that is dropped and logged); a shortcut the system refuses is logged too, and never stops the start (ADR-0014). Their keys are settings (`CoreSettings::shortcuts`, JAR-109, built), Ctrl+Space, Ctrl+Shift+P and Ctrl+Shift+S by default; the shell's `ShortcutService` registers them, publishes `shortcuts.state` (each shortcut's keys and `active`, `invalid`, `refused` or `unavailable`) and shows a notice for keys refused or invalid; `shortcut.list` reads the same state for a HUD that opens later. `shortcut.set` registers the new keys before letting the old ones go, so keys that cannot be read, that would be taken from typed text (no Ctrl, Alt or Super key, or Ctrl+Alt on a character key, AltGr on Windows), that another shortcut of Jarvis has, or that the system refuses leave the old ones active; accepted keys are recorded in `config.toml` through the `SettingsStore` port, one key with `toml_edit`. The settings screen that sends it is JAR-20, over the IPC bridge of JAR-17.
5. The assembled `Jarvis` is the Tauri state: the HUD's commands reach its orchestrator, and the HUD subscribes to its event bus (JAR-17).
6. When the window closes, the model server stops, then the last log lines are written.

Every tool call goes through the permission gate (`PermissionGate`, JAR-8, see Permissions). Optional services stay off until their ticket, each with a stand-in that says what is missing, never a fake: the voice (`NoVoice`, JAR-12 to JAR-16: the answers are not spoken) and the plugins (`NoPlugins`, JAR-7). The secrets are opened by the feature that needs them.

## Voice chain

Status: **planned** (JAR-12 to JAR-16). Imposed by spec §6.1. Built so far: microphone capture and sound levels (JAR-92, below); the sentence queue of speech synthesis and its stop (JAR-100, JAR-101, below); the speech engine and its voices (JAR-99, below); sherpa-onnx 2.0.3 linked statically in `jarvis-voice`, compiled and tested on the three systems (JAR-81, [ADR-0025](decisions/ADR-0025-sherpa-onnx-static-libraries.md)); speech detection and the last seconds of audio (JAR-93, below).

| Module | Implementation |
|---|---|
| Audio capture | Built: `AudioCapture`, `cpal` behind the `AudioBackend` trait (`SystemAudio`), mixed to mono in the audio callback into a wait-free `rtrb` ring, resampled to 16 kHz by `rubato`'s FFT resampler in the listening thread. A full ring drops the newest audio and counts it; a lost microphone is `voice.health` `no_device`. `Levels`: microphone level at most 30 times a second, only while reported. Planned: echo cancellation fed by the TTS output |
| Wake word "Jarvis" | openWakeWord (ONNX), model trained for the project (JAR-90) on data made by `scripts/wakeword/` (JAR-89, built: [research/wakeword-data.md](research/wakeword-data.md)) |
| Voice activity | Built: `SpeechDetector` cuts the audio in 32 ms frames for a `Vad` (the port) and reports `SpeechEvent`s, a start being `voice.speech_start`. `SileroVad`, Silero VAD through sherpa-onnx, is the `Vad`; sherpa-onnx applies the hysteresis (start above `threshold` for `min_speech`, go on above `threshold - 0.15`, end after `min_silence`). `AudioHistory` keeps the last seconds in memory, and an utterance starts `pre_speech` before the frame where speech was noticed. The bench (JAR-84, [ADR-0033](decisions/ADR-0033-silero-vad-v6.md)) chose Silero VAD v6.3 over the spec's v5 and its settings: threshold 0.5, `min_speech` 250 ms, `min_silence` 500 ms, `max_speech` 20 s, `pre_speech` 1.2 s; the code has no default, the listening thread (JAR-15) passes them. Silero takes 0.7 % of one core at rest on an i5-3470 (`examples/vad_cpu.rs`), and no 32 ms frame took over 32 ms under `stress-ng --cpu 4` |
| Speech recognition | sherpa-onnx, streaming transducer model, int8 on CPU, final text only: Nemotron 3.5 ASR Streaming 1.12 s, 3 threads above normal priority, 800 ms end silence, built in `jarvis-voice` (JAR-96; [stt-bench.md](research/stt-bench.md), JAR-85; [ADR-0034](decisions/ADR-0034-voice-models.md)) |
| Speech synthesis | Built: the sentence queue `Speaker` (JAR-100). One thread synthesizes through the `TtsEngine` trait while another plays through the `AudioOutput` trait, so the next sentence is ready when the previous one ends (EF-04). A sentence shorter than `min_sentence_chars` (0 by default, as [ADR-0032](decisions/ADR-0032-speech-synthesis-voices.md), proposed, sets it: the bench JAR-86 found that joining a short sentence costs about 500 ms of first sound) waits for the next one of its turn. `tts.started` goes just before a turn's first sample reaches the output, `tts.ended` after its last one, once `end_turn` is called, another turn speaks or a stop cuts it. `VoiceLink` has no end of turn yet: JAR-16 adds one for the core to call after a turn's last sentence. Built: stop (`Speaker::stop`, JAR-101): each turn under way has its own cancellation token, carried by its sentences and their audio, which `stop` cancels at once, so the output stops within 10 ms of audio, queued sentences, a held short one and the late audio of a synthesis under way are dropped, and `tts.ended` follows at once; a stopped turn stays silent until its `end_turn`, so a sentence the core was sending as it stopped is never heard, while a turn that starts after the stop speaks. Built: dropping the speaker never waits (JAR-121): it stops the sound and its threads end by themselves; `Speaker::shutdown`, blocking, also waits for them. Built: the engine (JAR-99, [ADR-0035](decisions/ADR-0035-speech-engine-voices-and-priority.md)): `Voices`, given to the `Speaker`, speaks each language with one voice of the `VoiceCatalog`, the models of `models.lock` that have a `[models.voice]` table (language, engine, speaker). Only Coqui's VITS CSS10 French voice has one ([ADR-0032](decisions/ADR-0032-speech-synthesis-voices.md), proposed; Piper needs a GPL phonemizer since sherpa-onnx 2.0 removed espeak-ng), so English answers get `TtsError::NoVoice` until the human picks a voice: never another language's voice. The voice of a language is the one `CoreSettings.voices` names, else its first voice in the manifest; an unknown voice or one of another language is refused. Each voice runs through sherpa-onnx with 2 threads and synthesizes a short sentence as it loads (warm-up). `VoiceSwitch::select` changes voices without a restart: it checks first, loads only the new voices, then swaps the `ArcSwap` the synthesis thread reads, so a refused or failed change keeps the voices in use; the voices it replaced are freed at the next switch, never on the synthesis thread. At start each language loads on its own: a voice that fails leaves only its language silent (`StartedVoices::unavailable`). The synthesis and playback threads, and the loading thread, run above other programs (`ThreadPriority`, one module per system): Windows `THREAD_PRIORITY_ABOVE_NORMAL`, Linux nice −10, set with `CAP_SYS_NICE`, else asked of rtkit over D-Bus, else what `RLIMIT_NICE` allows (often nothing), macOS `QOS_CLASS_USER_INTERACTIVE`. Planned: the voice link that wires them (JAR-15, JAR-16), the voice cut (JAR-102), the barge-in detection that calls `stop` (JAR-16), a real audio output |

The core owns every listening state and timer: the voice chain never pauses or resumes by itself. It reports voice activity (`voice.speech_start`), transcripts with their language (French or English, EF-03) and its health. After Jarvis speaks (an answer, « Je continue ? », a spoken notice), the core keeps listening without the wake word for `followUpMs` (20 s by default), so « oui » or « c'est fait » needs no « Jarvis ». Sound levels for the orb are sent only while the HUD is visible.

Constraints: no audio written to disk; everything on CPU; at rest only capture, VAD and wake word run; speech stops within 100 ms of `tts.stop()` or a barge-in.

The S2 spike's summary is [research/s2-voice-chain.md](research/s2-voice-chain.md) (JAR-88), and its models are listed in [research/voice.md](research/voice.md#the-chain-after-s2) ([ADR-0034](decisions/ADR-0034-voice-models.md), proposed). The models are chosen on benches run by `jarvis-bench` on the reference machine, at rest and under `stress-ng --cpu 4` (JAR-42, JAR-83): the crate replays WAV files into an engine through its `Recognizer` port and measures it, speaks answers through the `Speaker` with a voice behind `TtsEngine` (JAR-86), reads a speech detection model through `jarvis-voice`'s `Vad` port (JAR-84), and runs capture, detection and wake word at rest and the voice stop as a prototype of the chain (JAR-87); it is a development tool, not part of the application.

## Plugins

Status: **planned** (JAR-7, plugin tickets JAR-23 to JAR-34 and JAR-38 for reminders). Built into the build, never installed at runtime ([ADR-0004](decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).

A plugin contributes to up to three surfaces:

| Surface | What it brings | Runs as |
|---|---|---|
| Engine | MCP server (tools), Markdown skills, turn hooks, tool policies (confirmation, read-only, summary, path arguments) | Child process launched by the plugin host |
| Front | Widgets in `panel.left`, `panel.right`, `dock.bottom`, `overlay.toast`; each declares the events it receives and the commands it may send | Web Component in a sandboxed iframe |
| Interface | A theme (closed list of colour tokens) the user may select; radial menu entries that send a prompt, run a tool or open a widget | Declarative data |
| Settings | Typed settings filled in the HUD (`plugin.settings`, `plugin.configure`) | Passed to the MCP servers as `JARVIS_SETTING_<KEY>`; secrets in the system credential store |

Widgets see only what they need: tool and card events for their own plugin's calls, the conversation (`turn.started`, `turn.delta`) only with the `conversation` right, states and telemetry freely. They may send `turn.submit`, `turn.interrupt`, `speech.stop`, `listen.wake` and `tool.run`, as declared; the widget host refuses anything else and sets the plugin id of `tool.run` itself. A tool run from a widget or the radial menu starts a turn and is announced and validated like any other call.

Planned built-in plugins: `jarvis.websearch`, `jarvis.files` (files and screen), `jarvis.office`, `jarvis.mail`, `jarvis.agenda`, `jarvis.reminders`, `jarvis.writing`, `jarvis.study`.
A plugin that crashes is restarted three times, then disabled with a notification.

## HUD

Status: **empty window built** (JAR-1). Screens: JAR-17 to JAR-22. Mockups: the "Jarvis — Maquettes" design canvas.

- Svelte 5 + Vite + TypeScript in the Tauri webview, display only ([ADR-0005](decisions/ADR-0005-hud-svelte-vite.md)).
- One state store fed by core events; components read it and send commands.
- Modes: orb (160×160 window, bottom right) and full-screen translucent HUD.
- The core is drawn in SVG and CSS (or light WebGL), 30 fps at most, frozen when hidden.
- Accessibility: fully keyboard-driven, reduced-motion option, contrast ≥ 4.5:1.

## Permissions

Status: **built** in `jarvis-core` (`PermissionGate`, JAR-8, [ADR-0024](decisions/ADR-0024-permission-gate.md)), plugged in at start. See [ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md) and [ADR-0010](decisions/ADR-0010-announce-steps-and-validation-levels.md). Paths are canonicalized by the shell (`PathResolver`, with `soft-canonicalize`: links followed, dangling ones included) before the protected folder check, and the tool gets the canonical value; a card waits for `permission.decide` until the turn ends, and no answer runs nothing; « always allow » adds one precise rule to `permissions.toml`. Built (JAR-122, [ADR-0028](decisions/ADR-0028-protected-folders-asked.md)): a path in a protected folder is asked every time, in every mode and whatever a rule allows, for that access only; lasting access is given by taking the folder off the list in the settings; Jarvis's data folder and the folders the user forbids (`forbiddenFolders`) are refused with no question; default lists for Windows, Linux and macOS. Not yet: answering a card by typing or saying « oui » / « non » (JAR-17, voice chain).

Two rules: a path in a protected folder is asked every time (in Jarvis's data folder, refused); a file deletion, a system command, sending a mail or inviting others asks for confirmation. Everything else runs without confirmation.

Before a step that changes something, Jarvis says what it will do (« Je vais… »); validation then follows the user's `ValidationMode` (`off`, `sensitive` by default, `actions`, `all`), see [ADR-0010](decisions/ADR-0010-announce-steps-and-validation-levels.md). "Always allow" on a tool that asks for confirmation covers one precise value of one argument, never the whole tool (`PermissionRule::check`): the argument its manifest names (`alwaysAllowBy`, a mail's recipient), else its path; never for a system command or a call in a protected folder.

## Notices

Status: **partly built**: the core publishes its own notices (a failed model switch, JAR-43); plugin notices come with the plugin host (JAR-7), and saying a spoken notice as a turn of its own is still planned.

Notices (`notice`) tell the user something without being asked: a plugin disabled after three crashes, an update ready, or a plugin's notification, sent by its MCP server as `notifications/jarvis/notice` with the `notify` permission. A plugin's notice can carry buttons that run its own tools (`tool.run`, announced and validated like any call), and a tag: a later notice with the same tag replaces it, and `notifications/jarvis/notice_clear` closes it (`notice.closed`).

When `spoken`, Jarvis says it as a turn of its own (`UserInput::Notice`), written by the core without the model, once no turn runs and the user is not speaking, then keeps listening for the follow-up window. Quiet hours and the voice cut keep it silent. Plugins get the turn id in `_meta["jarvis/turnId"]` of each `tools/call`, to join logs (ENF-10).

**Reminders** are a built-in plugin, `jarvis.reminders`, not the core (spec §5, principle 1): it stores them, gives the model `reminders.*` tools (create, list, update, done, snooze, cancel; one-off or repeating by day, weekday, week, month or year in the local time zone), rings them as spoken notices with « C'est fait » and « Plus tard », clears the notice once answered by voice, and rings missed ones at start. `TurnContext` carries the current time and time zone so the model can turn « demain à 9 h » into a date. Its view in the HUD is its widget.

The model can also open a HUD view (`ui.show`: full screen, orb, settings, history), for « Jarvis, plein écran ». A widget belongs to its plugin, which opens it itself. The core's tools are `ui.show` and `load_skill` (`CORE_TOOLS`); the loop offers `ui.show` and checks the view, and the orchestrator publishes `ui.show { view }` (JAR-47).

## Settings

The settings screen reads and writes `CoreSettings` (`settings.get` / `settings.update`, with a revision like the permission settings): answer language, silence after « Jarvis » alone before rest (`idleTimeoutMs`, §6.1, 8 s), automatic pause of a conversation (`autoPauseMs`, EF-28, 1 min), follow-up window (`followUpMs`, 20 s), wake word sensitivity, microphone (`audio.devices`), voices by language, thinking mode, quiet hours, update check, reduced motion, the keys of the global shortcuts (`shortcut.set`, see « Start of Jarvis »). Plugin settings (`plugin.settings`) and permission settings (`permission.settings`) have their own commands. Voice off (EF-14) is global and kept across sessions ([ADR-0026](decisions/ADR-0026-voice-output-kept-in-config.md), **built**, JAR-102): the shell reads `voiceOutput` at start, and the orchestrator applies each `voice.output` at once (cutting the voice calls `tts.stop()`), then records it through the `SettingsStore` port. `jarvis-storage`'s `ConfigStore` implements it beside `ProfileStore`, one record of `config.toml` at a time, each editing only its key with `toml_edit` so comments and left-out keys stay. A record that fails leaves the change in use for the session and shows a notice. Turning the voice back on speaks only the sentences that come next, never past answers; a voice that refuses a sentence is not asked again in that turn. A key missing from the `settings` of `config.toml` takes its default, so a file saved by an older Jarvis stays readable, table by table (`[settings.shortcuts]` holding `wake` only keeps the other two defaults); a present value is kept, so a file saved with the old 6 s follow-up keeps it. `settings.update` still needs every field.

## Storage

Status: **built** in `jarvis-storage` (JAR-4) for the folder, the TOML files, the database and the secrets, and for the logs (JAR-60); models are written by `jarvis-models` (JAR-82), at first run by JAR-37. See [ADR-0012](decisions/ADR-0012-local-storage.md).

All local, under `Jarvis` in the system's local data folder by default (`%LOCALAPPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` on Linux, `~/Library/Application Support` on macOS), moved with the `JARVIS_DATA_DIR` environment variable (spec §6.6: configurable data folder).

| Item | Where | Format |
|---|---|---|
| Core settings, model profiles, active profile | `config.toml` | TOML parsed into `CoreSettings` and `ModelProfile`, unknown keys refused, atomic writes |
| Permission settings | `permissions.toml` | TOML parsed into `PermissionSettings` |
| Sessions, turns, memory | `jarvis.db` | SQLite (WAL, foreign keys), schema migrations with `user_version`; a turn is the JSON of `Turn`, written alone as it ends (`HistoryStore`, JAR-9) |
| Secrets (API keys, tokens) | System credential store, service `jarvis`: Windows Credential Manager, Linux Secret Service, macOS Keychain; no file fallback | Never in clear on disk or in logs |
| Plugin data | `plugins/<id>/` | Each plugin's own |
| Models | `models/<id>/` | GGUF and ONNX files listed in `models.lock`, size and SHA-256 checked before they go into place (JAR-82); `.partial/` keeps unfinished downloads |
| Logs | `logs/jarvis.log`, then `jarvis.log.1` (newest) to `jarvis.log.4` | JSON Lines, rotated past 10 MB, 5 files kept (the one being written included, about 50 MB) |

**Logs** (`jarvis_storage::logs`, ENF-10). The application installs the logger at start, before the window opens, and refuses to start when it cannot write it. Each line is one JSON object (`tracing-subscriber`'s `json` format): time (UTC), level, target, the event's fields, and `spans`, the fields of every span around it, outermost first. The orchestrator opens a `turn` span with `turn_id` and calls the engine inside it; the agent loop and the tools run in it, so every line of a turn carries its `turn_id`, also when a tool opens a span of its own. The level comes from `RUST_LOG` (`EnvFilter` syntax), `info` when unset; a filter that cannot be read stops the start instead of being ignored, and so does a bare word that is not a level (`debg`), which `EnvFilter` would read as a target and which would turn off the `info` default: a target takes its level explicitly (`jarvis_core=trace`). Right after the logger, a panic hook logs every panic (message, location, thread) and then runs the previous hook; Tauri panics when it cannot create the window of its configuration (`Failed to setup app`), so that failure is logged too. An error of the start is logged once the logger exists; the shell's `main` also shows any start error in a native message box (`rfd`) in a release build on Windows, which has no console, so an error before the logs exist (data folder, logs folder, `RUST_LOG`) is visible too. The filter never drops the `turn` span (`jarvis_protocol::TURN_SPAN`, JAR-66): the orchestrator opens it at the `error` level, so a level filter (`RUST_LOG=warn`) keeps it, and the logger enables it whatever the filter, so a filter naming only another crate (`jarvis_model=debug`, which adds no default level) keeps it too. Guaranteed: every line of a turn that the filter lets through, at any level and from any crate, carries the turn's `turn_id`. Not guaranteed: the other spans follow the filter, so a tool's `info` span is missing from the lines of a `warn` filter. Lines go through a channel to a writer thread (`tracing-appender`, not lossy: a turn waits for the disk only when 128,000 lines are already queued), and `rolling-file` rotates the file before the first line written once it reaches 10 MB, so a line is never cut; a rotated file deleted while Jarvis runs changes nothing, as `rolling-file` renames by fixed names and keeps no list of files; when Windows refuses a rename (another program holds a rotated file open), the lines go on into the same file and the next line tries again; if only the older renames were refused, older lines may go sooner than the file count says. At exit, dropping `LogGuard` waits about 1.1 s at most for the lines still queued (`tracing-appender`'s `WorkerGuard`: 100 ms to send the stop, then 1 s for the thread); lines still queued after that are lost. What a line holds is the caller's choice: never a secret, a token, the user's words, or the content of a file or a mail (`crates/jarvis-core/tests/turn_logs.rs` and `crates/jarvis-model/tests/chat.rs` check it with marker values at the `trace` level). llama-server's output stays unlogged until the S1 spike (JAR-41) checks it ([ADR-0013](decisions/ADR-0013-model-server-supervision.md)): its last error line goes only to the `down` reason shown in the HUD (an event, not a log line); the logs get the exit status and the state's name (`crates/jarvis-model/tests/supervision.rs` checks it).

Plugins (planned, JAR-7): the host's lines about a tool call are written in the turn's span, so they carry the `turn_id`. A plugin gets the turn's id in `_meta["jarvis/turnId"]` of each `tools/call` and writes it as `turnId` in its own log lines.

The spec's Markdown copy of each conversation is not kept: SQLite is the single source of truth (ADR-0012).

## Updates

Status: **planned** (JAR-35 to JAR-37). Spec §6.8.

- `tauri-plugin-updater`, checking `latest.json` from the GitHub release marked "Latest".
- A `vX.Y.Z` tag on `main` makes GitHub Actions build, sign and publish the installer.
- Progress is published as `update.state` (checking, downloading, ready with release notes, installed, failed); `update.install` restarts now or right after the running turn, never during one. The release notes are shown once at the first start of a new version.
- Models are too big for GitHub release files: a `models.lock` manifest (URL, SHA-256, size) drives background downloads, only when a model changes; the HUD shows their progress through `model.health { downloading }`. The manifest and its checked, resumable download are **built** (`jarvis-models`, JAR-82); the first-run download and its progress are JAR-37.

**Model manifest** (`models.lock` at the repository root, built into `jarvis-models`). TOML, format `version = 1`, unknown fields refused. Each `[[models]]` entry has an `id` (its folder, `<data>/models/<id>/`), a description, the license as its publisher states it, a home page, for a voice Jarvis speaks with a `[models.voice]` table (`lang`, `engine = "vits"`, `speaker`; JAR-99), and `[[models.files]]`: `name`, `url`, `size`, `sha256`, and `unpack = "tar_bz2"` for a sherpa-onnx archive, which is then the model's only file and is unpacked without its top folder. Addresses are `https` (`http` only on the loopback interface, for tests); Hugging Face addresses are pinned to a commit. A download goes to `<models>/.partial/<id>/<name>.part`, resumes with `Range` after a cut, keeps a file cut short to resume it, refuses and deletes a file longer than the manifest says or with another SHA-256, and starts over once when a resume fails (range refused, or the resumed file has another SHA-256); a redirect to plain `http` is refused; it fails after 30 s to connect or 60 s without a byte, with no overall limit and no retry by itself (the next run resumes); only a checked, flushed (`sync_all`) file is renamed into place, and an archive is unpacked into a temporary folder that replaces the model's folder (the old one is moved aside first and put back if the swap fails), with the archive's SHA-256 written last in `.archive.sha256`. A lock file (`<models>/.lock`) keeps a second run out of the folder.

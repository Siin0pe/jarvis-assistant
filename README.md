# Jarvis

[![CI](https://github.com/Siin0pe/jarvis-assistant/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Siin0pe/jarvis-assistant/actions/workflows/ci.yml)

Jarvis is a voice assistant for Windows and Linux that runs on your computer: speech recognition, the language model and the voice are local, so your voice and your conversations are not sent to an online AI service.

**Status:** beta. The builds are pre-releases on the [Releases page](https://github.com/Siin0pe/jarvis-assistant/releases). The interface is in French only; Jarvis speaks French or English.

## What it does

- You say "Jarvis", hold a key, click « Parler » or type. The answer is spoken and shown, and you can interrupt it.
- Reminders and timers, web search with its sources, playing, pausing and skipping in the music player already open, and questions about the computer (volume, applications, battery, disks, and windows on Windows) work from the first start.
- Functions you turn on in the settings: files, Word, PowerPoint and Excel documents, notes, revision sheets and quizzes from course files, rewriting the selected text, looking at the screen, a mailbox that takes a password (Free, Orange, OVH…), mail templates.
- Accounts you link in Connexions: Google (mail, calendar, Drive, Docs, Sheets) through the `jarvis.google` plugin, or another online [MCP](https://modelcontextprotocol.io/) server.
- It remembers things about you from one conversation to the next, and you can correct or delete them.

Some functions are Windows only, among them listing and arranging windows, screen capture, rewriting the selected text and editing documents open in Office ([plugins](plugins/README.md)).

## Principles

- **Local first.** No online model. What goes over the internet is a web search and the pages it reads, the download of models and updates, a search for an MCP server to link (the official registry and the servers found), and the services you link ([privacy policy](https://siin0pe.github.io/jarvis-assistant/privacy.html)).
- **You stay in control.** Each tool is set to « Toujours » (always), « Demander » (ask) or « Jamais » (never). A tool with a reason to confirm asks on a card by default, and the model never changes a permission ([ADR-0084](docs/decisions/ADR-0084-tool-permission-set-by-the-user.md), [ADR-0052](docs/decisions/ADR-0052-settings-changed-by-the-model.md)).
- **A small core, functions as plugins.** The core orchestrates, runs the agent loop and checks permissions; plugins are MCP servers in their own processes ([ADR-0004](docs/decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).
- **Multi-OS by design.** Code for one system sits in its own module; CI builds and tests Windows and Linux ([ADR-0014](docs/decisions/ADR-0014-windows-linux-macos.md)).
- **Checks are never bypassed.** The compiler, clippy, the CI scripts and the dependency policy are what keeps the repository safe, for people and coding agents alike: a change that needs a check weakened is not finished, and an exception needs the maintainers' agreement and a written reason ([AGENTS.md](AGENTS.md#checks-are-never-bypassed)).

## Install

Download the latest version from the [Releases page](https://github.com/Siin0pe/jarvis-assistant/releases):

| System | File | Notes |
|---|---|---|
| Windows 10 (1803 or later) or 11, x64 | `Jarvis_<version>_x64-setup.exe` | The reference platform. The installer is not code-signed yet, so SmartScreen warns |
| Linux x86_64 | `Jarvis_<version>_amd64.AppImage` | Ships no model server yet: set `JARVIS_LLAMA_SERVER` to your own [llama.cpp](https://github.com/ggml-org/llama.cpp) `llama-server` |

Installed copies update themselves. A beta build receives both beta and live releases.

### Graphics card

The Windows installer ships llama.cpp with CUDA (NVIDIA) and Vulkan (other cards, AMD included). At the first start Jarvis proposes a language model for the card's memory:

| Card memory | Model | Download |
|---|---|---|
| 4 GB | Qwen3.5-4B | 3.4 GB |
| 8 GB | Qwen3.5-9B | 6.6 GB |
| 16 GB | Qwen3.8-27B | 14.1 GB |
| 24 GB | Qwen4-35B-A3B | 33.5 GB |
| 24 GB (second choice) | Muse-Glimmer-1.5-30B | 21.3 GB |

The sizes cover the model and its vision part, in decimal gigabytes; the speech recognition and voice models come on top. With less than 4 GB, the 4 GB model is proposed and Jarvis says the card is too small.

### First start

A guided setup asks where to keep the models, checks the machine, lets you pick the voice and the language model, tests the microphone and downloads the models.

## Build from source

Install the [requirements](docs/setup.md#requirements) (on Windows, the MSVC Build Tools and Rust's MSVC toolchain among them), then:

```sh
git clone https://github.com/Siin0pe/jarvis-assistant.git
cd jarvis-assistant
npm install           # frontend dependencies; also turns on the pre-push hook (.githooks/)
cargo build           # the Rust workspace
npm run tauri dev     # run the app in development mode
```

To answer, a development build also needs a `llama-server` of your own, named by `JARVIS_LLAMA_SERVER`; the first start downloads the models. [docs/setup.md](docs/setup.md) lists every command.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md): the workflow, the checks and how to propose a plugin. Coding agents start with [AGENTS.md](AGENTS.md).

## Architecture

```mermaid
flowchart LR
    Mic(["Microphone"]) --> Voice["jarvis-voice"]
    Voice -- "what you said" --> Core["jarvis-core"]
    Core -- "chat" --> Model["jarvis-model"]
    Model -- "HTTP 127.0.0.1" --> LLM["llama-server"]
    Core -- "tool calls" --> Plugins["jarvis-plugins"]
    Plugins -- "MCP" --> Servers["plugin servers"]
    Core -- "history, settings" --> Storage["jarvis-storage"]
    Core -- "events" --> HUD["HUD (Svelte)"]
    Core -- "sentences" --> Voice
    Voice --> Speaker(["Speaker"])
```

`jarvis-shell`, the Tauri application, assembles these parts in one process; `llama-server` and the plugin servers run beside it. The core depends only on `jarvis-protocol`, whose traits the other crates implement. Details: [docs/architecture.md](docs/architecture.md).

## Layout

```
crates/
  jarvis-protocol/    shared types, events and traits
  jarvis-protocol-derive/  the derive that reads an enum's wire names from serde
  jarvis-core/        orchestrator, agent loop, tools, permissions, sessions, memory
  jarvis-voice/       microphone, echo cancellation, speech detection, wake word, speech recognition and synthesis
  jarvis-storage/     data folder, TOML configuration, SQLite history and memory, secrets, logs
  jarvis-model/       starts and supervises the local llama-server, streams chat with it
  jarvis-models/      model manifest (models.lock) and checked model downloads
  jarvis-process/     child processes that die with Jarvis, with their whole tree
  jarvis-plugins/     starts a plugin's MCP server and talks to it (rmcp)
  jarvis-ooxml/       OOXML packages and Word documents: the ZIP container, an XML tree, page-aware .docx reading and a new sheet
  jarvis-plugin-kit/  shared helpers of the plugin servers: atomic file write, data folder and stdio start
  jarvis-desktop/     the computer, the same on every system: battery, sound volume, applications, windows
  jarvis-spoken/      names as they are heard: case, accents, ligatures and separators, shared by the files and system plugins
  jarvis-cli/         `jarvis` command-line client (status, ask, pause, stop)
  jarvis-bench/       voice benches: replays audio into an engine, speaks answers, and measures them
  jarvis-shell/       Tauri 2 app and HUD (Svelte 5 + Vite)
plugins/              built-in plugins (plugins/README.md)
models.lock           model manifest: address, size and SHA-256 of each model file
docs/                 setup, architecture, decisions, research and the HUD mockups (docs/design/)
```

## Documentation

| Document | Content |
|---|---|
| [docs/setup.md](docs/setup.md) | Requirements, commands, releases |
| [docs/code-examples.md](docs/code-examples.md) | Patterns to copy: errors, ts-rs types, untrusted input, logs, tests, Tauri, Svelte |
| [docs/architecture.md](docs/architecture.md) | How the system fits together, and what is built today: an index, one file per part in `docs/architecture/` |
| [docs/decisions/](docs/decisions/) | Architecture decision records (ADRs) |
| [docs/research/](docs/research/) | Open leads and prototypes, not commitments |
| [TODO.md](TODO.md) | What the repository carries for now, and when to remove it |
| [docs/rules/](docs/rules/) | The rules by theme (concurrency, tests, security, …) and the numbers of the specification; a crate's rules are in its own `AGENTS.md` ([ADR-0176](docs/decisions/ADR-0176-agent-rule-budgets-and-paths.md)) |

## License and credits

Jarvis is under the [MIT license](LICENSE). The code copied into `vendor/` keeps its own licenses ([vendor/README.md](vendor/README.md)).

Models are downloaded from their publishers, not stored in this repository; [models.lock](models.lock) gives the exact files and the license of each:

| Model | Used for | License |
|---|---|---|
| [Qwen](https://huggingface.co/Qwen) 3.5, 3.8 and 4 | language and vision | Apache-2.0 |
| [Muse-Glimmer](https://huggingface.co/ggml-org/Muse-Glimmer-1.5-30B-GGUF) 1.5 30B | language and vision | Apache-2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | speech detection | MIT |
| [Nemotron 3.5 ASR Streaming](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) | speech recognition | OpenMDW-1.1 |
| [Canary 180M Flash](https://huggingface.co/nvidia/canary-180m-flash), [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | optional second recognition pass | CC-BY-4.0 |
| [Pocket TTS](https://huggingface.co/kyutai/pocket-tts-without-voice-cloning) | the voices | CC-BY-4.0 (weights); each voice CC0 or CC-BY-4.0 |

Main libraries and programs: [llama.cpp](https://github.com/ggml-org/llama.cpp), [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [Pocket TTS](https://github.com/kyutai-labs/pocket-tts), [sonora](https://crates.io/crates/sonora) (echo cancellation), [cpal](https://github.com/RustAudio/cpal), [Tauri](https://tauri.app/), [Svelte](https://svelte.dev/), [Tokio](https://tokio.rs/), [the MCP Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) and [SQLite](https://sqlite.org/). The licenses allowed for dependencies are listed in [deny.toml](deny.toml).

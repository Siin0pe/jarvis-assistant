# jarvis-assistant

Jarvis is a voice-driven desktop assistant: a language model served by llama.cpp, speech recognition and synthesis, a HUD, and built-in plugins (files, web search, reminders, Office, study, writing, screen, system, mail templates, notes).

**Platforms:** Windows 10 and 11, x64. Linux x86_64: development builds only, some functions are Windows-only ([ADR-0014](docs/decisions/ADR-0014-windows-linux-macos.md)). macOS: not built ([ADR-0069](docs/decisions/ADR-0069-macos-out-of-ci.md)).

The interface is in French only (`crates/jarvis-shell/src/lib/texts.ts`).

## Getting started

Install the [requirements](docs/setup.md#requirements), then:

```sh
npm install           # frontend dependencies (npm workspaces)
cargo build           # the whole Rust workspace
npm run tauri dev     # run the HUD in dev mode
```

All build, test and check commands are in [docs/setup.md](docs/setup.md).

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
  jarvis-desktop/     the computer, the same on Windows, Linux and macOS: battery, sound volume, applications
  jarvis-cli/         `jarvis` command-line client (status, ask, pause, stop)
  jarvis-bench/       voice benches: replays audio into an engine, speaks answers, and measures them
  jarvis-shell/       Tauri 2 app and HUD (Svelte 5 + Vite)
plugins/              built-in plugins; echo/ is the test plugin, never shipped, files/ is jarvis.files, office/ drives Word, PowerPoint and Excel through COM and edits closed .docx files, reminders/ is jarvis.reminders, screen/ looks at the screen, study/ writes revision sheets and exercises from course files and runs oral quizzes, websearch/ searches the Web and reads pages, writing/ rewrites the selected text in any application
models.lock           model manifest: address, size and SHA-256 of each model file
docs/                 setup, architecture, decisions, research and the HUD mockups (docs/design/)
```

## Documentation

| Document | Content |
|---|---|
| [docs/setup.md](docs/setup.md) | Requirements, commands, conventions |
| [docs/code-examples.md](docs/code-examples.md) | Patterns to copy: errors, ts-rs types, untrusted input, logs, tests, Tauri, Svelte |
| [docs/architecture.md](docs/architecture.md) | How the system fits together, and what is built today: an index, one file per part in `docs/architecture/` |
| [docs/decisions/](docs/decisions/) | Architecture decision records (ADRs) |
| [docs/research/](docs/research/) | Open leads and prototypes, not commitments |
| [AGENTS.md](AGENTS.md) | Instructions for AI coding agents (also read through `CLAUDE.md`): the checks, the commands, the git workflow, and the index of the rules |
| [docs/rules/](docs/rules/README.md) | The rules by theme (concurrency, tests, security, …) and the numbers of the specification; a crate's rules are in its own `AGENTS.md` ([ADR-0075](docs/decisions/ADR-0075-agent-files-by-zone.md)) |

## Workflow

Tickets live in Linear, team **JAR**. Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)): `main` is the only long-lived branch. One short-lived branch per ticket (`feat/jar-N`, `fix/jar-N`), a PR to `main`, squash merge. Commits follow [Conventional Commits](https://www.conventionalcommits.org/) with `Refs: JAR-N` or `Fixes: JAR-N` in the footer.

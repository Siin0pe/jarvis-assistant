# Architecture

How Jarvis fits together, one file per part. Each part says whether it is **built** or **planned**. The specification ("Jarvis — Cahier des charges", the *spec*) holds the requirements; the Linear tickets (team JAR) are the most up-to-date plan, and win when they differ from the spec.

| Part | Read it for |
|---|---|
| [overview.md](architecture/overview.md) | How Jarvis fits together: the processes, the crates, the dependencies between them, ports and adapters, and the modules of each crate. |
| [core.md](architecture/core.md) | `jarvis-core` and the protocol it speaks. |
| [voice.md](architecture/voice.md) | `jarvis-voice`: capture, echo cancellation, wake word, recognition and synthesis. |
| [model.md](architecture/model.md) | `jarvis-model` and `jarvis-models`: llama-server, its requests and the installed models. |
| [storage.md](architecture/storage.md) | `jarvis-storage`: SQLite, the configuration files and the credential store. |
| [shell.md](architecture/shell.md) | `jarvis-shell`: the Tauri application and the Svelte HUD. |
| [plugins.md](architecture/plugins.md) | The built-in plugins, which are MCP servers, and the host that runs them. |
| [distribution.md](architecture/distribution.md) | How a change is checked and how an installed application is updated. |

The rules for working on each part are in [AGENTS.md](../AGENTS.md) and the files it lists. Decisions are in [docs/decisions/](decisions/).

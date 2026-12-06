# ADR-0022: The shell assembles Jarvis

- Status: Accepted; `voice_output` off with the voice stand-in superseded by [ADR-0026](ADR-0026-voice-output-kept-in-config.md); the `CoreToolsOnly` stand-in (point 3) superseded by [ADR-0024](ADR-0024-permission-gate.md); the voice stand-in `NoVoice` (point 3) superseded by [ADR-0038](ADR-0038-voice-service-client.md)
- Date: 2026-12-05
- Tickets: JAR-62
- Supersedes: in [ADR-0018](ADR-0018-profile-manager.md), the `load` of the `ProfileStore` port (point 2)

## Context

Every part of a text turn was built and tested apart: the storage (`jarvis-storage`), the model server (`LlamaServerManager`) and its client (`LocalModel`), the agent loop (`AgentLoop`), the profiles (`ProfileManager`), the orchestrator and the event bus (`jarvis-core`). Nothing assembled them: the application opened an empty window. The core defines ports and never depends on an adapter crate (`AGENTS.md`, module layout), so the assembly belongs to the application. JAR-62 asks for the services of a text turn to be classed as required or optional, a start that fails and names a missing required service, and no missing service silently replaced by a fake.

## Decision

1. **The shell is the composition root**: `Jarvis::assemble` (`jarvis-shell`, `assembly.rs`) builds the adapters and plugs them into the core's ports. The assembled `Jarvis` is the Tauri state, for the HUD's bridge (JAR-17).
2. **Required**, the start fails with a message that names it: the data folder, `config.toml`, `jarvis.db` (opened and migrated; the sessions keep it with JAR-9), the system time zone (IANA name, for the system prompt), the llama-server program, a model profile, and that profile's files, checked at assembly with `LaunchSpec::new` rather than when the model starts in the background. The model is required: the ticket lists only the voice, the plugins and the secrets as optional. When the models are downloaded at first start (JAR-37), a missing model file becomes the `downloading` state instead.
3. **Optional**, off until their ticket, each with a stand-in that says what is missing:
   - the voice: `NoVoice` refuses to speak or change the microphone mode, hears nothing, and the answers are not spoken (`voice_output` off);
   - the plugins: `NoPlugins` offers no tool and refuses to enable a plugin;
   - the permission gate: `CoreToolsOnly` allows the core's own tools (`ui.show` opens a view, `load_skill` reads a skill; neither touches the user's files or the system) and refuses every other call. It asks the user nothing; JAR-8 replaces it.
   - the secrets are opened by the feature that needs them.
   `NoPlugins` and `CoreToolsOnly` live in `jarvis-core`, next to the ports and the parts that replace them; `NoVoice` lives in the shell, until the voice chain's crate exists.
4. **The llama-server program** is `llama-server` next to the Jarvis executable, where Tauri puts a sidecar (spec §6.8, shipped by JAR-35), or the path in `JARVIS_LLAMA_SERVER`, already used by the real server test, for a development build.
5. **`config.toml` is read once**: the shell reads it and splits it (`Config::into_parts`) into the core's settings and the saved profiles, which `ProfileManager::new` takes. The `ProfileStore` port keeps only `save_active`, which records a switch: its `load`, `StoreError::Read` and `ProfileError::Store` are gone, as nothing else read the profiles. Before, the start read the file twice, once for the settings and once through the port.
6. **The window does not wait for the model**: assembly runs no task; in Tauri's `setup`, a task starts the relay of the model's health to the orchestrator, then the model. The relay must run before a command can arrive: the orchestrator accepts a turn while it knows no health. When the window closes, the model server stops before the last log lines are written.

## Consequences

- `cargo tauri dev` starts Jarvis only with `config.toml` naming a profile, its model file in `<data>/models/`, and llama-server found; the error names what is missing.
- JAR-7, JAR-8 and the voice chain replace one stand-in each, in `Jarvis::assemble`; nothing else changes.
- `jarvis-shell` depends on `jarvis-core`, `jarvis-model`, `jarvis-protocol` and `jarvis-storage`; the core still depends on none of the adapters.
- A test assembles Jarvis with a fake llama-server answering over HTTP and runs a typed request end to end, through the real orchestrator, agent loop, model client and server manager; others check that each missing required service is named.

## Sources

- JAR-62 (Linear) and its acceptance criteria.
- Project specification §5 (one process, llama-server beside it), §6.3 and §6.8 (llama-server as a Tauri sidecar).
- [ADR-0013](ADR-0013-model-server-supervision.md), [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), [ADR-0018](ADR-0018-profile-manager.md).
- [jiff `TimeZone::try_system`](https://docs.rs/jiff/1.1.0/jiff/tz/struct.TimeZone.html#method.try_system): the system time zone, mapped to an IANA name on Windows.

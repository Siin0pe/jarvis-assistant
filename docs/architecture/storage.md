# Storage

`jarvis-storage`: SQLite, the configuration files and the credential store.

## Storage

Status: **built** in `jarvis-storage` for the folder, the TOML files, the database and the secrets, and for the logs;
models are written by `jarvis-models`, and by the application itself at start ([ADR-0047](../decisions/ADR-0047-models-installed-by-the-application.md)). See [ADR-0012](../decisions/ADR-0012-local-storage.md).
Each adapter keeps the crate it reaches outside in one module — `rusqlite` and `rusqlite_migration` under `database/`, `keyring_core` in `secrets`, `tracing_subscriber` in `logs` — and wraps that crate's error in a leaf of the module, so the crate's shared `StorageError` names no outside crate;
the TOML file read and its atomic write live in one place, `toml_file`.

All local, under `Jarvis` in the system's local data folder by default (`%LOCALAPPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` on Linux, `~/Library/Application Support` on macOS), moved with the `JARVIS_DATA_DIR` environment variable (spec §6.6: configurable data folder).
The models alone can live in `<chosen>/Jarvis/models` when `config.toml` records `modelsFolder` ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)): the key is an absolute path ending in `Jarvis/models`, and a relative one, one with `..` or one with another suffix stops the start. `DataDir::resolve` reads it; a missing key keeps `<data>/models/`. A chosen folder is never created at start: when it is absent (its disk gone), Jarvis starts, `DataDir::create` only warns, and the model store refuses with `ModelFailure::Folder` without downloading. The models folder is one of Jarvis's own folders (`OwnFolders`): a tool path in it is refused like the data folder, even when it is absent, and `PermissionGate::new` keeps its configured path when the disk cannot resolve it. Each start rewrites `<data>/models-folder.txt` (UTF-16LE with a BOM and a line end) from the key and deletes it without the key, for the Windows uninstaller ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)).
A move records `modelsFolder`, `previousModelsFolder` and a rewritten `customModel` (when the brought model was inside the old folder) in one atomic edit through `SettingsStore::save_models_folder`; the next start's cleanup deletes from `previousModelsFolder` only the files identical in the current folder and clears the key through `clear_previous_models_folder` ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)).

| Item | Where | Format |
|---|---|---|
| Core settings, model profiles, active profile, `modelsFolder`, `previousModelsFolder` | `config.toml` | TOML parsed into `CoreSettings` and `ModelProfile`, unknown keys refused, atomic writes; `modelsFolder` is an absolute path ending in `Jarvis/models`; `previousModelsFolder` is an absolute path ending in `models`, without `..`; `SettingsStore::save_models_folder` writes both and rewrites `customModel` in the same write; the first-launch folder step records `modelsFolder` there before any download ([ADR-0129](../decisions/ADR-0129-first-launch-models-folder.md)) |
| Permission settings | `permissions.toml` | TOML parsed into `PermissionSettings`, unknown keys refused; an older rule on one value is converted as it is read, nothing written until the next record (`load_permissions`, [ADR-0161](../decisions/ADR-0161-permissions-on-whole-tools-only.md)) |
| Sessions, turns, memory | `jarvis.db` | SQLite (WAL, foreign keys), schema migrations with `user_version`; a turn is the JSON of `Turn`, written alone as it ends (`HistoryStore`) |
| Secrets (API keys, tokens) | System credential store, service `jarvis`: Windows Credential Manager, Linux Secret Service, macOS Keychain; no file fallback | Never in clear on disk or in logs |
| Plugin settings | `config.toml`, table `[pluginSettings."<id>"]`; a `secret` setting in the credential store as `<plugin id>/<key>` | Each value checked against its declaration when read; one Jarvis cannot read keeps the plugin from starting (`ConfigStore`'s `PluginStore`) |
| Connections | `config.toml`, table `[connections."<id>"]` (name, address, publisher), read with `deny_unknown_fields`; their tokens in the credential store as `mcp:<id>/oauth`, never in the file | `ConfigStore`'s `ConnectionStore` and `ConnectionVault` ([ADR-0102](../decisions/ADR-0102-connections.md)) |
| Plugin data | `plugin-data/<id>/` (`DataDir::plugin_data`) | Each plugin's own. Never under `plugins/`: an installation in the data folder keeps the build's plugins there, and each folder of it is read as a plugin. At start, `DataDir::create` moves a plugin's data folder found in `plugins/` (named `jarvis.<name>`, no manifest) to `plugin-data/` by a rename, and leaves it in place, logged, when its place is taken |
| Models | `<data>/models/<id>/`, or `<chosen>/Jarvis/models/<id>/` with `modelsFolder` | GGUF and ONNX files listed in `models.lock`, size and SHA-256 checked before they go into place; `.<name>.sha256` beside a file records the digest it is checked with, so a start does not hash it again; `.partial/` keeps unfinished downloads; a chosen folder that is absent is not created and its models are not downloaded (`ModelFailure::Folder`) |
| Logs | `logs/jarvis.log`, then `jarvis.log.1` (newest) to `jarvis.log.4` | JSON Lines, rotated past 10 MB, 5 files kept (the one being written included, about 50 MB) |
| Uninstaller pointer | `models-folder.txt` (`MODELS_FOLDER_FILE`, `DataDir::create`) | The chosen models folder in UTF-16LE with a BOM and a line end, rewritten from `config.toml` at each start and removed without `modelsFolder`; the Windows uninstaller and `jarvis-models fetch` (when `--dest` is omitted) read it; the uninstaller removes only `<chosen>\Jarvis\models`, then `Jarvis` if empty ([ADR-0128](../decisions/ADR-0128-models-in-a-chosen-folder.md)) |

**Logs** (`jarvis_storage::logs`, ENF-10). The application installs the logger at start, before the window opens, and refuses to start when it cannot write it.
Each line is one JSON object (`tracing-subscriber`'s `json` format): time (UTC), level, target, the event's fields, and `spans`, the fields of every span around it, outermost first.
The `Orchestrator` opens a `turn` span with `turn_id` and calls the engine inside it; the agent loop and the tools run in it, so every line of a turn carries its `turn_id`, also when a tool opens a span of its own.
The level comes from `RUST_LOG` (`EnvFilter` syntax), `info` when unset;
a filter that cannot be read stops the start instead of being ignored, and so does a bare word that is not a level (`debg`), which `EnvFilter` would read as a target and which would turn off the `info` default: a target takes its level explicitly (`jarvis_core=trace`).
Right after the logger, a panic hook logs every panic (message, location, thread) and then runs the previous hook; Tauri panics when it cannot create the window of its configuration (`Failed to setup app`), so that failure is logged too.
An error of the start is logged when the logger exists;
the shell's `main` also shows any start error in a native message box (`rfd`) in a release build on Windows, which has no console: a French title, what to do (fix the line quoted for a TOML file, else start again then reinstall), then the error itself, so an error before the logs exist (data folder, logs folder, `RUST_LOG`) is visible too.
The filter never drops the `turn` span (`jarvis_protocol::TURN_SPAN`): the `Orchestrator` opens it at the `error` level, so a level filter (`RUST_LOG=warn`) keeps it, and the logger enables it whatever the filter, so a filter naming only another crate (`jarvis_model=debug`, which adds no default level) keeps it too.
Guaranteed: every line of a turn that the filter lets through, at any level and from any crate, carries the turn's `turn_id`.
Not guaranteed: the other spans follow the filter, so a tool's `info` span is missing from the lines of a `warn` filter.
Lines go through a channel to a writer thread (`tracing-appender`, not lossy: a turn waits for the disk only when 128,000 lines are already queued), and `rolling-file` rotates the file before the first line written after it reaches 10 MB, so a line is never cut;
a rotated file deleted while Jarvis runs changes nothing, as `rolling-file` renames by fixed names and keeps no list of files;
when Windows refuses a rename (another program holds a rotated file open), the lines go on into the same file and the next line tries again; if only the older renames are refused, older lines may go sooner than the file count says.
At exit, dropping `LogGuard` waits about 1.1 s at most for the lines still queued (`tracing-appender`'s `WorkerGuard`: 100 ms to send the stop, then 1 s for the thread); lines still queued after that are lost.
What a line holds is the caller's choice: never a secret, a token, the user's words, or the content of a file or a mail (`crates/jarvis-core/tests/it/turn_logs.rs` and `crates/jarvis-model/tests/it/chat.rs` check it with marker values at the `trace` level). llama-server's output stays unlogged until the S1 spike (JAR-41) checks it ([ADR-0013](../decisions/ADR-0013-model-server-supervision.md)): its last error line goes only to the `down` reason shown in the HUD (an event, not a log line);
the logs get the exit status and the state's name (`crates/jarvis-model/tests/it/supervision.rs` checks it).

Plugins: the host's lines about a tool call are written in the turn's span, so they carry the `turn_id`. A plugin gets the turn's id in `_meta["jarvis/turnId"]` of each `tools/call` and writes it as `turnId` in its own log lines.

The spec's Markdown copy of each conversation is not kept: SQLite is the single source of truth (ADR-0012).

# Security and untrusted input

Checks that fail closed, parsers and what a model or a webview may send. Part of the rules of [AGENTS.md](../../AGENTS.md).

## Checks that fail closed

- **A security check fails closed on what it did not see, and checks a rule where it applies**: a path argument the call leaves out refuses the call, since a tool falling back on a folder of its own choice would escape the protected folders. A claim the HUD makes about privacy fails closed too: an unknown list of plugins never reads as « no plugin ». Prove a security check with the real adapter, not only with a fake.
- **Never make up a permissive default for something a security check knows nothing about**: missing information refuses. A tool its manifest leaves out gets no policy and never runs, and so does a name under the core's plugin that is no `CoreToolName` (`core_policy`, [ADR-0053](../decisions/ADR-0053-undescribed-tools-refused.md)).
- **Refuse a declaration nothing acts on**: a manifest that declares a surface Jarvis does not read (`front.popups`, `front.widgets`, `interface`, `engine.hooks`) is refused before it loads (`ManifestError::RetiredSurface`). A protocol command no service handles is the same dead weight: the core's router answers `unknown_command`; check the route, not only the declaration.
- **Check a request before any side effect it causes**: validate, then act, so a mistyped profile name in `profile.select` never ends the running turn. Call a command's own method only after reading what else it does: `profile.select` stops the voice and the running turn, which would cut Jarvis's own answer when the model asks for the switch.

## Parsing untrusted input

- **A command from the HUD or the CLI carries only what the user can say themselves**: `turn.submit` carries text and file paths only; the core builds voice, action and notice, so a webview cannot send a `notice` (read back to the model as Jarvis's words) or an `action` in a plugin's name. Put `deny_unknown_fields` on every enum and struct parsed from outside, nested ones included (`UserInput`, `PipeFrame`).
- **Fill file defaults where the file is read, never with `#[serde(default)]` on a protocol type**: `CoreSettings` would let a partial `settings.update` reset a field; `jarvis-storage` overlays config.toml's keys on the defaults instead.
- **An attached path is a name, never a right, and the page writes no file**: the gate judges each read. Never give the page `tauri-plugin-fs`: the shell saves a pasted image (`save_image`, ADR-0126).
- **`#[serde(deny_unknown_fields)]` does not cover a unit variant of an internally tagged enum**: `{"view":"fullscreen","page":"x"}` parses as `Fullscreen`. Parse model input into a flat arguments struct with `deny_unknown_fields`, then map it to the protocol enum (`jarvis-core/src/ui_show.rs`).
- **A streaming XML parser checks tag names, not how deep the tree nests**: `quick-xml` has no depth limit, so a deep part can overflow the stack of a recursive walk or drop, which aborts; an OOXML part is refused past `MAX_DEPTH` (128) when it is parsed.
- **A sum of durations is made safe where it is validated**: `Duration + Duration` panics on overflow, so a setting carrying absurd durations (`EndpointSettings::end_silence + detector_start`) would panic ahead of its own check; the sum goes through `saturating_add` and the total is refused (`InvalidSettings`).

## Untrusted output and what the user is told

- **Keep untrusted output in its own field, never folded into a message that gets logged**: a child's error output is never logged whole, as llama-server's may quote a request; only lines of `jarvis-model`'s `server_log` closed list reach the log (ADR-0088). `ProcessExit` keeps the status (logged) apart from its last line (only in the HUD's `down` reason), and a log line names the state, not its `Debug`.
- **A storage or command error logs a fixed summary, never the raw input**: `StorageError::TomlRead`'s message gives file, error kind, line and column, while the whole `toml` error that quotes the faulty line sits in `details` for the message box. A refused command logs its name and `CommandError::code()`, never its `Display` or reason, which can carry the model's raw arguments (`shortcut.set`'s keys) or a webview's name.
- **Never log secrets, tokens, or file and mail contents**.
- **A plugin writes no HTML and no privacy promise in Jarvis's name**: a plugin's words stay text drawn by the HUD, in a sandboxed frame for its window, and what left the computer is said from the core's own check, never by a plugin's text.
- **A panic's message never reaches the log unless it is a constant of the code**: a built one can quote the request. The panic hook logs a `&'static str` payload alone, and the log writer cuts tokio's `JoinError` texts after the message's marker (`jarvis-storage`'s `logs/redact.rs`), so a new site that logs a task's error needs nothing.
- **A privacy claim names every right that goes online, never `network` alone**: spec §5 principle 5 counts `mail` and `agenda` as passing by internet. The rights that reach the internet sit in one shared `ONLINE` (`src/lib/settings/rights.ts`), read by every screen that tells where data goes.
- **Keep a `role="status"` region mounted and change its text**: a region inserted with its text already in it is often not announced.

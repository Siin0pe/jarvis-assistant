# Security and untrusted input

Part of the rules of [AGENTS.md](../../AGENTS.md).

## Checks that fail closed

- **A security check fails closed on what it did not see, and checks a rule where it applies**: a path argument left out refuses the call, since a tool's own fallback folder would escape the protected ones. A claim the HUD makes about privacy fails closed too: an unknown list of plugins never reads as « no plugin ». Prove a security check with the real adapter, not only with a fake.
- **Never make up a permissive default for something a security check knows nothing about**: missing information refuses. A tool its manifest leaves out gets no policy and never runs, and so does a name under the core's plugin that is no `CoreToolName` (`core_policy`, [ADR-0053](../decisions/ADR-0053-undescribed-tools-refused.md)).
- **Refuse a declaration nothing acts on**: a manifest that names a hook nothing calls is refused (`ManifestError::HooksNotCalled`, ADR-0062). So is a protocol command no service handles: the core's router answers `unknown_command`; check the route, not only the declaration.
- **Check a request before any side effect it causes**: validate, then act, so a mistyped profile name never ends the running turn. Read what else a command's method does before calling it: `profile.select` stops the voice and the running turn, Jarvis's own answer included.

## Parsing untrusted input

- **A command from the HUD or the CLI carries only what the user can say themselves**: `turn.submit` carries text and the paths of files only, and the core builds voice, action and notice, so a webview cannot send a `notice` (read back to the model as Jarvis's own words) or an `action` in a plugin's name. Put `deny_unknown_fields` on every enum and struct parsed from outside, nested ones included (`UserInput`, `PipeFrame`). Fill the defaults of a file where it is read, never with `#[serde(default)]` on a protocol type, which lets a `settings.update` that leaves out a field reset it silently; `jarvis-storage` overlays `config.toml`'s keys on the defaults instead.
- **An attached path is a name, never a right, and the page writes no file**: the gate judges each read as any other, the core's own included, and only a tool that reads may open one unasked (`opens`, `ToolRules::check`). The shell saves a pasted image (`save_image`). Never give the page `tauri-plugin-fs`: each path a dialog gave joins its one scope, so a page taken over could overwrite an attached file ([ADR-0126](../decisions/ADR-0126-attached-files.md)).
- **`#[serde(deny_unknown_fields)]` does not cover a unit variant of an internally tagged enum**: `{"view":"fullscreen","page":"x"}` parses as `Fullscreen`. Parse model input into a flat arguments struct with `deny_unknown_fields`, then map it to the protocol enum (`jarvis-core/src/ui_show.rs`).
- **A streaming XML parser checks tag names, not how deep the tree nests**: `quick-xml` has no depth limit, so a part can nest deep enough to overflow the stack of a recursive walk or drop, which aborts; an OOXML part is refused past `MAX_DEPTH` (128) when it is parsed.
- **A sum of durations is made safe where it is validated**: `Duration + Duration` panics on overflow, so absurd durations in a setting (`EndpointSettings::end_silence + detector_start`) would panic ahead of its own check; the sum goes through `saturating_add` and the total is refused by the settings' check (`InvalidSettings`).

## Untrusted output and what the user is told

- **Keep untrusted output in its own field, never folded into a message that gets logged**: a child's error output is never logged whole, as llama-server's may quote a request: only the lines of `jarvis-model`'s `server_log` closed list reach the log (ADR-0088), and `ProcessExit` keeps the status (logged) apart from its last line (only in the HUD's `down` reason), and a log line names the state, not its `Debug`. `StorageError::TomlRead`'s message gives the file, the kind of error and the line and column, and the whole `toml` error, which quotes the faulty line, sits in `details` for the message box alone. A refused command logs its name and `CommandError::code()`, never its `Display` or its reason, which can carry the model's raw arguments (`shortcut.set`'s keys) or a name the webview sent (a microphone's).
- **Never log secrets, tokens, or file and mail contents**.
- **A panic's message never reaches the log unless it is a constant of the code**: a built one can quote the request. The panic hook logs a `&'static str` payload alone, and the log writer cuts tokio's `JoinError` texts after the message's marker (`jarvis-storage`'s `logs/redact.rs`), so a new site that logs a task's error needs nothing.
- **A privacy claim names every right that goes online, never `network` alone**: spec §5 principle 5 counts `mail` and `agenda` as passing by internet. The rights that reach the internet sit in one shared `ONLINE` (`src/lib/settings/rights.ts`), read by every screen that tells where data goes.
- **Keep a `role="status"` region mounted and change its text**: a region inserted with its text already in it is often not announced.

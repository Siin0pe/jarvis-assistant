# Code examples

Patterns this repository uses. Copy them instead of inventing a variant. Snippets marked *sketch* show a pattern for code that does not exist yet; names in them are illustrative. The rules behind them are in [AGENTS.md](../AGENTS.md).

## Errors instead of panics

Return the error to the caller; never `unwrap()` or `expect()` outside tests ([Rust Book ch. 9](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)).

```rust
// Wrong: a start failure panics, and the error never reaches `main`.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}

// Right (crates/jarvis-shell/src-tauri): the error goes up to `main`, which
// shows it (a release build on Windows has no console).
/// Starts Jarvis and blocks until it ends; returns the exit code.
///
/// # Errors
///
/// Returns an error when the data folder, the logs or a service Jarvis needs
/// cannot be set up, or when Tauri cannot build the application.
pub fn run() -> anyhow::Result<i32> { /* … */ }

fn main() -> anyhow::Result<()> {
    match jarvis_shell_lib::run() {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            jarvis_shell_lib::show_start_failure(&err);
            Err(err)
        }
    }
}
```

Instead of `unwrap()`:

```rust
let value = maybe_value?;                                     // propagate
let Some(value) = maybe_value else { return Err(Error::Missing) }; // let-else
let value = maybe_value.unwrap_or_default();                  // only if a default makes sense
```

A default must mean "nothing there", never "could not read it". Review every `unwrap_or*`, `.ok()` and `unwrap_or_default()` for that:

```rust
// Wrong: skills that cannot be read become "no skills", and the plugin runs half-enabled.
let found = skills::from_docs(docs).unwrap_or_else(|reason| {
    tracing::warn!(%reason, "cannot read the skills");
    Vec::new()
});

// Right (crates/jarvis-core/src/agent.rs): the plugin is refused whole, before anything starts.
let found = skills::from_docs(std::mem::take(&mut plugin.skills)).map_err(|reason| {
    EngineError::Skills { plugin_id: plugin.plugin_id.clone(), reason }
})?;
```

Fine as defaults: an optional field of a wire format (`id` missing from an OpenAI tool-call piece), and a plain `lock()`: shared data sits behind `parking_lot`'s `Mutex` and `RwLock`, which have no poisoning, so there is no `PoisonError` to handle (ADR-0018).

A library error type uses `thiserror`, with a lowercase message and no trailing punctuation (C-GOOD-ERR):

```rust
#[derive(Debug, thiserror::Error)]
pub enum RuleError {
    #[error("rule for {0}: the argument must be a JSON pointer")]
    BadPointer(String),
}
```

## Documenting a function that can fail

Every public function returning `Result` has an `# Errors` section, every one that can panic a `# Panics` section (C-FAILURE, enforced by clippy):

```rust
/// Checks a peer's [`Hello`] against this build.
///
/// # Errors
///
/// [`CommandError::VersionMismatch`] when the peer speaks another
/// [`PROTOCOL_VERSION`].
pub fn check_version(peer: Hello) -> Result<(), CommandError> { /* … */ }
```

## Silencing a lint

Only with `#[expect]` and a reason, as an attribute, never a comment and never `#[allow]` (clippy `allow_attributes` and `allow_attributes_without_reason`): an expectation that suppresses nothing fails the build (`unfulfilled_lint_expectations`).

```rust
// Wrong
#[allow(clippy::too_many_lines)] // one case per event
#[allow(clippy::too_many_lines, reason = "one case per event")]

// Right
#[expect(clippy::too_many_lines, reason = "one case per event")]
```

## A type that crosses the HUD boundary

Defined once in `jarvis-protocol`; `cargo test --workspace --all-features` writes its TypeScript to `crates/jarvis-shell/src/lib/protocol/`. Commit the generated files with the Rust change ([ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md)).

```rust
/// Events published by the core to the HUD, the CLI and the plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all_fields = "camelCase")] // tag = discriminated union in TS
#[ts(export)]
pub enum Event {
    #[serde(rename = "turn.started")]                    // name from the spec
    TurnStarted { input: UserInput },
    // …
}

/// A struct: fields in camelCase on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventEnvelope {
    pub seq: u64,
    pub ts_ms: u64,                  // "tsMs", a JSON number (TS_RS_LARGE_INT = "number")
    pub turn_id: Option<TurnId>,     // "turnId": TurnId | null
    pub event: Event,
}
```

- On a tagged enum, `rename_all` renames the variants only: use `rename_all_fields = "camelCase"` for their fields.
- `crates/jarvis-protocol/build.rs` checks this when the crate compiles: a `snake_case` field on the wire fails `cargo build`, with the file and field in the warnings.
- `config.toml`, `permissions.toml` and the plugin manifest (`jarvis-plugin.toml`) are `camelCase` too, since they are parsed into protocol types: `defaultEnabled`, `readOnly`, `confirmWhen`.
- IDs are string newtypes (`TurnId(String)`), never integers. Keep numbers below 2^53.
- A fieldless enum derives `Debug, Clone, Copy, PartialEq, Eq, Hash` (C-COMMON-TRAITS).

## Untrusted input

*Sketch.* Arguments from the model or the webview are parsed into a strict type before anything runs ([ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md)):

```rust
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)] // an injected extra field fails
struct DeleteArgs {
    path: String,
}

let args: DeleteArgs = serde_json::from_value(call.arguments.clone())?;
let path = std::fs::canonicalize(&args.path)?;          // resolve `..` and links first
if protected_folders.iter().any(|p| path.starts_with(p)) {
    return Err(GateError::Protected(path));               // refused in every mode
}
// The card shows `path`, and the tool runs with this same `path`.
```

- `deny_unknown_fields` does not reject extra fields on a **unit** variant of an internally tagged enum (`{"type":"status","x":1}` is accepted). Harmless when the variant carries no data; never rely on it to carry data.
- A rule from the webview or a file is checked, not trusted: `PermissionRule::check` refuses one that names no tool.
- A number from outside never sizes an allocation: a tool-call `index` streamed by the server, used as a length, grows a vector to its value.

```rust
// Wrong: index 4_000_000_000 allocates without limit.
self.calls.resize_with(piece.index + 1, PartialCall::default);

// Right (crates/jarvis-model/src/chat/stream.rs): a new call takes the next index, a jump is refused.
if piece.index == self.calls.len() {
    self.calls.push(PartialCall::default());
}
let Some(call) = self.calls.get_mut(piece.index) else {
    return Err(ChatError::Protocol(format!("tool call index {} skips a call", piece.index)));
};
```

## Files on disk

A file that must never be left half written (`config.toml`, `permissions.toml`) is written to a temporary file, flushed to the disk, then renamed over the old one. Every file of the data folder goes through `crates/jarvis-storage/src/atomic.rs`:

```rust
// Wrong: `fs::write` then `rename`. The rename can reach the disk before the
// data, and a power loss leaves an empty file.
// Wrong: a temporary file with a fixed name (`config.toml.tmp`). Two saves at
// once write into the same one, and one rename loses its file.

// Right:
let mut file = NamedTempFile::new_in(folder)?; // unique name, same volume
file.write_all(bytes)?;
file.as_file().sync_all()?;                    // FlushFileBuffers on Windows
file.persist(path).map_err(|err| err.error)?;  // MoveFileExW on Windows
```

A file another process may hold open while Jarvis replaces it is renamed with std instead: `persist` calls `MoveFileExW`, refused (access denied) while anyone reads the file, and std renames with POSIX semantics, which replace a file opened with `FILE_SHARE_DELETE`, as std opens every file. `keep` comes first: it clears the temporary attribute `tempfile` sets on Windows, which a rename would carry over. From `plugins/reminders/src/store/file.rs`:

```rust
let kept = file.into_temp_path().keep().map_err(|err| err.error)?;
if let Err(error) = fs::rename(&kept, path) {
    if fs::remove_file(&kept).is_err() { /* a leftover temporary file is harmless */ }
    return Err(error);
}
```

- A temporary file that is not persisted is deleted by `NamedTempFile`.
- Windows refuses (access denied) a rename while another one replaces the same file: the owner of the file serializes its saves.

- No unit test can simulate a power loss, and crash-testing tools (LazyFS, CrashMonkey) only run on Linux: say so in the function's doc instead of writing a test that proves nothing.

A value read back from storage is checked, never guessed. From `crates/jarvis-storage/src/database/sql.rs`:

```rust
// Wrong: a negative value read as 0, an unknown kind as a default kind.
// Right: an error.
fn from_sql(ms: i64) -> rusqlite::Result<u64> {
    u64::try_from(ms).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Integer, Box::new(err))
    })
}
```

## Database migrations

From `crates/jarvis-storage/src/database.rs` ([ADR-0012](decisions/ADR-0012-local-storage.md)):

```rust
// The plain migrations are a constant list; `Migrations::from_slice(&[M::up(...)])`
// written inline does not compile as a `const` (E0493).
const MIGRATION_LIST: &[M<'static>] = &[
    M::up("CREATE TABLE sessions (...) STRICT;"),
    // A released migration is never edited: a change appends a new `M::up`.
];

// A migration that runs code (a hook) cannot be in the `const`: the whole
// list is built once, in a `LazyLock`.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    let mut migrations = MIGRATION_LIST.to_vec();
    migrations.push(M::up_with_hook("ALTER TABLE sessions ADD COLUMN ...;", fill_column));
    Migrations::new(migrations)
});

#[test]
fn migrations_are_valid() {
    assert!(MIGRATIONS.validate().is_ok()); // runs every migration on an empty database
}
```

- SQL lives only in `jarvis-storage`. Queries take parameters (`?1`), never values pasted into the string; a `LIKE` filter escapes `%`, `_` and `\` and adds `ESCAPE '\'`.

## OS-specific code

Behind a trait describing what the caller needs, with one submodule per system; Windows and Linux are checked by CI, macOS is kept portable without CI ([ADR-0014](decisions/ADR-0014-windows-linux-macos.md), [ADR-0069](decisions/ADR-0069-macos-out-of-ci.md)):

```rust
// crates/jarvis-process/src/system.rs
pub(crate) mod contract; // trait System: start, kill and drop a process with all it started

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod unsupported;
#[cfg(windows)]
mod windows; // job object
```

A need of the crate itself takes the same shape, its trait in a leaf both the parent and each system's file import, and a struct of one name in every file:

```rust
// crates/jarvis-desktop/src/contract.rs: a trait per need
pub(crate) trait VolumeControl {
    fn read(&self) -> Result<Volume, DesktopError>;
    fn set(&self, level: Level) -> Result<Volume, DesktopError>;
}

// crates/jarvis-desktop/src/windows/volume.rs (linux/ and macos/ declare the same struct)
pub(crate) struct SystemVolume;
impl VolumeControl for SystemVolume { /* Core Audio */ }

// crates/jarvis-desktop/src/lib.rs: the system chosen once, for every need
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux as system;

pub fn read_volume() -> Result<Volume, DesktopError> {
    system::SystemVolume.read()
}
```

When a library already describes the capability, pick its implementation behind one constructor instead of adding a trait: `Secrets::system()` chooses the credential store with one `#[cfg]` function per system.

## Ports and adapters

A trait the core depends on uses the contract's types, in `jarvis-protocol`; the implementation lives in its own crate and the application wires them ([ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md)):

```rust
// Wrong: the port uses the HTTP client's types and the adapter lives in the core,
// so jarvis-core depends on jarvis-model and reqwest.
// crates/jarvis-core/src/agent/ports.rs
use jarvis_model::{ChatError, ChatRequest, LlamaClient};
pub trait ChatModel { async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError>; }
pub struct LocalModel { client: LlamaClient, server: Arc<dyn ModelServer> }

// Right: contract in the protocol, adapter beside the client.
// crates/jarvis-protocol/src/traits.rs   pub trait ChatModel { … }  (types in chat.rs)
// crates/jarvis-model/src/chat.rs        pub struct LocalModel; impl ChatModel for LocalModel { … }
// crates/jarvis-core/Cargo.toml          jarvis-protocol only: `cargo tree -p jarvis-core` shows no jarvis-model
```

Each protocol trait has a mock behind the `mock` feature (`MockChatModel`, `MockModelServer`…): tests of other crates use it instead of writing their own.

## Iterators, copies and moves

Prefer iterators when they say the intent (Rust Book ch. 13); keep a `for` when the loop carries state, awaits in order, fills several collections or only has a side effect:

```rust
// An iterator: a filter and a map into one collection.
let history = turns.iter().filter(|turn| turn.id != current).flat_map(past_turn);
let messages: Vec<_> = once(system).chain(history).chain(once(request)).collect();

// A for: two collections and a warning per skipped item.
for tool in registered {
    if owners.contains_key(&tool.spec.name) {
        tracing::warn!(tool = %tool.spec.name, "tool name already taken");
        continue;
    }
    owners.insert(tool.spec.name.clone(), tool.plugin_id);
    specs.push(tool.spec);
}
```

Never copy a value that grows at each step; build it once and add to it, and move what is not needed any more:

```rust
// Wrong: each step of a turn (up to 13) copies the whole conversation, images included.
let request = ChatRequest { messages: messages.to_vec(), tools: specs.to_vec(), .. };

// Right (crates/jarvis-core/src/agent/run.rs): one request per turn, read by reference.
let mut request = ChatRequest { messages: prompt::conversation(context, &skills), tools: specs, .. };
request.messages.push(ChatMessage::Assistant { text, tool_calls: requested }); // moved, not cloned
let text = result_text(&result);
emit(events, EngineEvent::ToolResult(result));                                  // moved after reading it
```

## Async

Never hold a lock across a long `.await` that another call may need to cancel. Hold it only to swap the task and its cancel token:

```rust
// Wrong: `stop()` waits for the lock until the model has loaded (up to 120 s).
let mut supervisor = self.supervisor.lock().await;
let running = launch_until_ready(&self.inner, profile, &cancel).await?; // lock held
*supervisor = Some(spawn_supervision(running, cancel));

// Right (crates/jarvis-model/src/manager.rs): the task loads, the lock is released.
let (started, outcome) = oneshot::channel();
{
    let mut slot = self.supervisor.lock().await;
    let cancel = CancellationToken::new();
    let task = tokio::spawn(supervise::run(inner, profile.clone(), cancel.clone(), started));
    slot.supervisor = Some(Supervisor { cancel: cancel.drop_guard(), task });
}
outcome
    .await
    .map_err(|_closed| ModelError::Start("stopped before being ready".to_owned()))?
```

Inside the task, race **every** wait with the token, not only the main loop: a health check awaited outside `select!` keeps `stop` waiting up to its 10 s timeout on a frozen server.

```rust
let checked = tokio::select! {
    biased;
    () = cancel.cancelled() => return None,
    checked = health::probe(&client, &base_url, timeout) => checked,
};
```

Cancelling a task does not stop the side effects it already has in hand. One delta can complete several sentences, handed to the voice one by one: a cancel that reaches only the engine lets the second sentence be spoken after « stop ».

```rust
// Wrong: the cancel only reaches the engine.
for sentence in ready {
    self.voice.speak(sentence, turn_id.clone(), lang).await?;
}

// Right (crates/jarvis-core/src/orchestrator/turn_speech.rs): checked before each sentence.
fn can_speak(&self, log: &TurnLog, cancel: &CancellationToken) -> bool {
    if cancel.is_cancelled() || self.voice_failed {
        return false;
    }
    let shared = log.shared.lock();
    shared.is_open(&log.turn_id) && shared.config.settings.voice_output
}
```

## Module layout

```
crates/jarvis-protocol/src/
  settings.rs      only settings (CoreSettings, QuietHours, AudioDevice)
  notice.rs        notices: a notice is not a setting
  update.rs        UpdateState
  plugin.rs        PluginState and PluginInfo, and the `pub use` of the manifest
  plugin/
    manifest.rs    the manifest types and ManifestError, built on interface/settings
    core.rs        the core plugin's id and the tools it gives the model
    validate.rs    the validation logic (its parts in validate/)
  lib.rs           `pub use` of every public type, so moves change no caller
```

Two siblings that need the same thing share a third module, never each other's insides: the orchestrator knows the agent loop only through `Engine`, so the `ui.show` contract both read sits in `jarvis-core/src/ui_show.rs`, not in `agent`.

In `jarvis-storage`, `database.rs` keeps the connection and migrations, `database/history.rs`, `database/memory.rs` and `database/listing.rs` hold one domain each, and `database/sql.rs` the value conversions they share (a child imports a sibling, never its parent's helpers). An intra-doc link names its full path (`crate::StorageError::Sqlite`), so a move does not break it.

## Logging

Every log line of a turn carries its id, so logs from all components join (ENF-10):

```rust
use jarvis_protocol::TURN_SPAN;
use tracing::Instrument;

// Async code (tokio): attach the span with `.instrument()`. Never hold
// `span.enter()` across an `.await` (tracing docs).
async move {
    tracing::info!(tool = %call.tool, "tool call allowed");
    if let Err(err) = run_tool(&call).await {
        tracing::warn!(error = %err, "tool call failed");
    }
}
// `ERROR` level: `RUST_LOG=warn` keeps the span (an `info_span!` is
// dropped), and the application's logger keeps it under any filter.
.instrument(tracing::error_span!(TURN_SPAN, turn_id = %turn.id))
.await;
```

`tokio::spawn` starts a task outside any span: a task spawned during a turn takes the turn's span with it.

```rust
use tracing::Instrument;

// Called inside the turn's span (the orchestrator does it for the engine).
tokio::spawn(run(parts, context, cancel, events).in_current_span());
```

Never log secrets, tokens or the content of files and mails: log a tool's name, not its arguments or its result.

## Tests

```rust
// Unit test, same file, can see private items (Rust Book ch. 11).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_an_unknown_time_zone() {
        let err = local_datetime(1_796_373_000_000, "Mars/Olympus").unwrap_err();
        assert!(err.starts_with("unknown time zone"), "{err}");
    }
}
```

- Contract tests across the public API go in `crates/<crate>/tests/` (for example `tests/it/contract.rs` and `tests/it/contract_commands.rs` of `jarvis-protocol` check the exact JSON of every event and command).
- Helpers shared by several test files go in `tests/support/<name>.rs`, included with `#[path]`: a file in a subfolder is not compiled as a test of its own. The Rust Book uses `tests/common/mod.rs` (ch. 11.3); this repository has no `mod.rs`. Items there are `pub(crate)` (`unreachable_pub` refuses `pub`):

```rust
// crates/jarvis-models/tests/download.rs
#[path = "support/file_server.rs"]
mod file_server;
```

- A crate with many test files links them as one binary, as `jarvis-core` and `jarvis-protocol` do: `tests/it/main.rs` declares a module per file, and `tests/it/support.rs` each helper once, so no file is compiled twice (clippy `duplicate_mod`):

```rust
// crates/jarvis-core/tests/it/support.rs
#[path = "../support/fakes.rs"]
pub(crate) mod fakes;

// crates/jarvis-core/tests/it/agent_loop.rs
use crate::support::fakes;
```

- Every new behaviour and every bug fix gets a test that fails without the change.
- Code that reads untrusted input (the model's stream and tool calls, a transcript) gets [`proptest`](https://docs.rs/proptest) properties next to its examples, in the same `mod tests`: the same output whatever the cutting of a stream (`SentenceSplitter`, `ChatStream`, cuts inside a UTF-8 character included), an oracle written from the contract (`ui_show`'s schema), and no panic on any `String` or bytes. Keep the default 256 cases; run more locally with `PROPTEST_CASES=20000`. A failing case is saved in `proptest-regressions/`: turn it into a named `#[test]` with the fix.
- A generator follows the format's specification, not intuition: CommonMark reads `<à@jarvis.fr>` as text, because an address autolink is ASCII only. Check the spec before calling such a failure a bug.

```rust
proptest! {
    #[test]
    fn any_cut_gives_the_same_sentences(
        text in any_text(),
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        prop_assert_eq!(split_in_pieces(&text, &cuts), split(&text));
    }
}
```
- `cargo-fuzz` is not used: it needs a nightly compiler ([ADR-0008](decisions/ADR-0008-dependency-version-policy.md) allows stable releases only) and, on Windows, MSVC's AddressSanitizer ([rust-fuzz book](https://rust-fuzz.github.io/book/cargo-fuzz/setup.html)). Adopting it takes a new ADR.
- A crate's root doc has an example that runs as a doctest:

```rust
//! ```
//! use jarvis_protocol::Command;
//!
//! let command: Command = serde_json::from_str(r#"{"type":"status"}"#)?;
//! assert_eq!(command, Command::Status);
//! # Ok::<(), serde_json::Error>(())
//! ```
```

## Tauri security

`crates/jarvis-shell/src-tauri/tauri.conf.json` keeps an explicit CSP and lists capabilities ([Tauri security](https://v2.tauri.app/security/)):

```json
"security": {
  "csp": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'; form-action 'none'",
  "capabilities": ["default", "orb"]
}
```

- Never set `"csp": null` to make an error go away: fix the source, or add the one origin needed.
- Without `"capabilities"`, every file in `capabilities/` is enabled. Keep the list explicit.
- A new Tauri plugin or API adds only the permission it needs to its window's capability file (`crates/jarvis-shell/src-tauri/capabilities/`), never a wildcard. A CSP source is there only for a feature that is on.

## HUD (Svelte 5)

Display only: state comes from core events, actions go back as commands ([ADR-0005](decisions/ADR-0005-hud-svelte-vite.md)). Each window builds one `HudStore` and connects it to a `TauriSource` (`src/lib/bridge/feed.ts`): the shell sends a snapshot of the core, then the bus's events, over a Tauri `Channel` the HUD opens with the `subscribe` command, and the HUD acknowledges each message once applied (`feed_ack`), so the shell never sends faster than the HUD reads ([ADR-0045](decisions/ADR-0045-hud-event-feed.md)). From `src/App.svelte`:

```svelte
<script lang="ts">
  import { CoreClock, TauriSource } from "./lib/bridge/feed";
  import { HudStore } from "./lib/stores/hud.svelte";

  let live: HudStore | null = $state(null);     // runes, not stores or `let` reactivity

  $effect(() => {
    const clock = new CoreClock();               // the core's time, set by each message
    const store = new HudStore(clock);
    live = store;
    return store.connect(new TauriSource(clock, (message) => console.error("the core's event feed failed", message)));
  });
</script>
```

A screen reads the store's state and sends commands through `send` (`src/lib/bridge/send.ts`), the one caller of Tauri's `invoke` for commands; it reads the `CommandOutcome`, never a resolved promise as a success:

```svelte
<script lang="ts">
  import type { HudStore } from "../stores/hud.svelte";
  import type { Send } from "../bridge/send";
  import { texts } from "../texts";

  let { store, send }: { store: HudStore; send: Send } = $props();
  let listening = $derived(store.state.listen?.value === "active");
</script>

<!-- A real button with a label, reachable with the keyboard (ENF-07); its words come from `texts/`. -->
{#if listening}
  <button type="button" onclick={() => send({ type: "listen.pause" })}>{texts.keys.actions.pause}</button>
{/if}

<style>
  @media (prefers-reduced-motion: reduce) {
    * { animation: none; transition: none; }
  }
</style>
```

- Use the generated types from `src/lib/protocol/`; never redeclare a protocol type by hand.
- Show model and tool text with `{text}`, never `{@html text}`.
- Interactive elements are `<button>`, `<a href>`, `<input>` with a `<label>`, never a `<div>` with a click handler.
- Contrast ≥ 4.5:1 for text; animations at 30 fps at most, frozen when the window is hidden.

## Commits

```
refactor(shell): return startup errors instead of panicking

Refs: JAR-2
```

Short Conventional Commit subject, footer `Refs: JAR-N` or `Fixes: JAR-N`, no AI co-author line.

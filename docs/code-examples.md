# Code examples

Patterns this repository uses, most of them taken from real fixes. Copy them instead of inventing a variant. Snippets marked *sketch* show a pattern for code that does not exist yet; names in them are illustrative. The rules behind them are in [AGENTS.md](../AGENTS.md).

## Errors instead of panics

Return the error to the caller; never `unwrap()` or `expect()` outside tests ([Rust Book ch. 9](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)).

```rust
// Before: crashed the app on a startup failure.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}

// After (crates/jarvis-shell/src-tauri): the error goes up to `main`.
/// Starts the Tauri application and blocks until the window is closed.
///
/// # Errors
///
/// Returns the [`tauri::Error`] when Tauri fails to create the window or the
/// webview.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}

fn main() -> tauri::Result<()> {
    jarvis_shell_lib::run()
}
```

Instead of `unwrap()`:

```rust
let value = maybe_value?;                                     // propagate
let Some(value) = maybe_value else { return Err(Error::Missing) }; // let-else
let value = maybe_value.unwrap_or_default();                  // only if a default makes sense
```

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

Only with a reason, as an attribute, never a comment (clippy `allow_attributes_without_reason`):

```rust
// Wrong
#[allow(clippy::too_many_lines)] // one case per event

// Right
#[allow(clippy::too_many_lines, reason = "one case per event")]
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
- "Always allow" is checked, not trusted: `PermissionRule::check` refuses a rule on a whole tool that asks for confirmation.

## OS-specific code

*Sketch.* Behind a trait describing what the caller needs, with the Windows implementation in its own submodule ([ADR-0001](decisions/ADR-0001-windows-only.md)):

```rust
// crates/jarvis-core/src/ipc.rs
/// Receives commands from the `jarvis` CLI.
pub trait CliTransport { /* … */ }

#[cfg(windows)]
mod windows; // named pipe implementation, nothing for other systems
```

## Module layout

```
src/
  settings.rs      only settings (CoreSettings, QuietHours, AudioDevice)
  notice.rs        notices: a notice is not a setting
  update.rs        UpdateState
  plugin.rs        manifest types and plugin state
  plugin/
    validate.rs    the validation logic, moved out once plugin.rs passed 800 lines
  lib.rs           `pub use` of every public type, so moves change no caller
```

## Logging

Every log line of a turn carries its id, so logs from all components join (ENF-10):

```rust
use tracing::Instrument;

// Async code (tokio): attach the span with `.instrument()`. Never hold
// `span.enter()` across an `.await` (tracing docs).
async move {
    tracing::info!(tool = %call.tool, "tool call allowed");
    if let Err(err) = run_tool(&call).await {
        tracing::warn!(error = %err, "tool call failed");
    }
}
.instrument(tracing::info_span!("turn", turn_id = %turn.id))
.await;
```

Never log secrets, tokens or the content of files and mails.

## Tests

```rust
// Unit test, same file, can see private items (Rust Book ch. 11).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_needs_three_numbers() {
        assert!(is_semver("1.2.3"));
        assert!(!is_semver("1.2"));
    }
}
```

- Contract tests across the public API go in `crates/<crate>/tests/` (for example `tests/contract.rs` checks the exact JSON of every event and command).
- Every new behavior and every bug fix gets a test that fails without the change.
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
  "csp": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: asset: http://asset.localhost; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'",
  "capabilities": ["default"]
}
```

- Never set `"csp": null` to make an error go away: fix the source, or add the one origin needed.
- Without `"capabilities"`, every file in `capabilities/` is enabled. Keep the list explicit.
- A new Tauri plugin adds only the permission it needs to `capabilities/default.json` (`"core:default"` today), never a wildcard.

## HUD (Svelte 5)

*Sketch* (the HUD bridge comes with JAR-17). Display only: state comes from core events, actions go back as commands ([ADR-0005](decisions/ADR-0005-hud-svelte-vite.md)).

```svelte
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import type { EventEnvelope } from "./lib/protocol/EventEnvelope"; // generated by ts-rs

  let listening = $state(false);                 // runes, not stores or `let` reactivity
  let label = $derived(listening ? "Listening" : "Idle");

  $effect(() => {
    const stop = listen<EventEnvelope>("core-event", ({ payload }) => { // event name set by JAR-17
      if (payload.event.type === "listen.state") listening = payload.event.state === "active";
    });
    return () => { stop.then((unlisten) => unlisten()); };
  });
</script>

<!-- A real button with a label, reachable with the keyboard (ENF-07). -->
<button type="button" aria-label="Stop" onclick={interrupt}>{label}</button>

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

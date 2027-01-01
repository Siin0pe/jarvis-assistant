# AGENTS.md: crates/jarvis-protocol/

Rules for the shared types, their serde attributes, the ports and the generated bindings. The root [AGENTS.md](../../AGENTS.md) and the theme files of [docs/rules/](../../docs/rules/) apply as well.

- Shared types, events, commands and traits live in `crates/jarvis-protocol`; they derive `serde` and `ts-rs`, and `cargo test` regenerates `crates/jarvis-shell/src/lib/protocol/`, committed with the Rust change ([ADR-0247](../../docs/decisions/ADR-0247-hud.md)).
- IDs are strings, no serialized integer exceeds 2^53; serialized fields are `camelCase` (`rename_all` on structs, `rename_all_fields` on enums), and model or webview input parses with `#[serde(deny_unknown_fields)]` ([ADR-0240](../../docs/decisions/ADR-0240-untrusted-data.md)). Never render model or tool data with Svelte's `{@html}`.
- **A port takes the contract's types, never an implementation's**: shared traits and their types go in `jarvis-protocol`, so `jarvis-core` never depends on an adapter or on what the adapter uses (`reqwest`) ([ADR-0235](../../docs/decisions/ADR-0235-core-and-adapters.md)).
- **A name written in two places comes from one, or a test a new variant cannot skip ties them**: `#[derive(WireName)]` writes `Command::name()`, `ModelHealth::kind`, `ListenState::as_str`, `MemoryKind::as_str`, `Lang::code` and `CommandError::code` from serde attributes, and the command names test matches without a wildcard. A stored value takes the wire name only with a test pinning the stored text (`memory_kinds_are_stored_as_their_wire_text`).

# ADR-0191: Tools declare `hearsRequest` instead of the core naming reminders

- Status: Superseded by [ADR-0229](ADR-0229-no-plugin-receives-the-users-words.md)
- Date: 2026-12-29
- Ticket: JAR-721
- Amends: decision 1 of [ADR-0182](ADR-0182-reminders-check-what-the-user-said.md) (the core reads a tool capability from the gate instead of hardcoding `jarvis.reminders` and its changing tool names)

## Context

[ADR-0182](ADR-0182-reminders-check-what-the-user-said.md) moved the checks of spoken days, delays and timer changes out of `jarvis-core` and into `jarvis.reminders`, but left `REMINDERS_PLUGIN` and the list of five changing tool names (`CHANGING`) in `jarvis-core` (`agent/said.rs`, `agent/run/execute.rs`). The core should hold no business feature or plugin-specific tool names (spec §5, principle 1), while keeping the privacy guard that only `jarvis.reminders` receives the user's words.

## Decision

1. **Per-tool capability `hearsRequest`.** A tool in `jarvis-plugin.toml` declares `hearsRequest = true` (`ToolPolicy::hears_request`, `#[serde(default)]`, carried into `ToolRules::hears_request`), on the model of `mail` (JAR-722). All six tools of `jarvis.reminders` declare it.
2. **Reserved by manifest validation.** `PluginManifest::validate` in `jarvis-protocol` refuses `hearsRequest = true` on any plugin outside a closed list beside validation, currently limited to `jarvis.reminders` (`ManifestError::HearsRequestReserved`). Connections declare nothing Jarvis trusts and always set `hears_request: false` (`connections/policy.rs`).
3. **One capability, two rights.** `hearsRequest` grants both receiving `_meta["jarvis/said"]` and being trusted when a failed result carries `_meta["jarvis/unrun"]`. A tool without a rule or without `hearsRequest` receives neither.
4. **Past-turn `done` derived from capability and `access`.** `PlanGate::hears(plugin, tool)` and `PlanGate::changes_heard(tool)` (both `false` by default) replace `REMINDERS_PLUGIN` and `CHANGING`. A past tool call marks `SaidTurn::done` when its tool both declares `hearsRequest` and changes data (`ToolEffect::Changes`).

## Consequences

- `jarvis-core` no longer references `jarvis.reminders` or its tool names; adding another built-in plugin that needs the user's words touches only the reserved list in `jarvis-protocol` and that plugin's manifest.
- `PROTOCOL_VERSION` bumps to 91 for the new `ToolPolicy.hearsRequest` field; no stored data migrates.
- The reservation relies on the plugin id: third-party installable plugins (JAR-536) will need verified origin before any manifest can hold a reserved capability.
- Past calls in conversation history carry only the tool name, not the plugin id, so `PlanGate::changes_heard` looks up by tool name, which is unique across running servers.

## Alternatives considered

- **Keep a constant list of plugin ids and tool names in the core.** Leaves business names in `jarvis-core`.
- **Open `hearsRequest` to every manifest.** Any plugin could read the user's words, breaking ADR-0182's privacy guard.
- **Put the flag on `[engine]` instead of each tool.** The gate only registers per-tool policies (`PlanGate::register`), and reads versus changes are already declared per tool.

## Sources

- `crates/jarvis-protocol/src/plugin/manifest.rs`, `crates/jarvis-protocol/src/plugin/rules.rs`, `crates/jarvis-protocol/src/plugin/validate.rs`, `crates/jarvis-core/src/agent/ports.rs`, `crates/jarvis-core/src/agent/said.rs`, `crates/jarvis-core/src/agent/run/execute.rs`, `plugins/reminders/jarvis-plugin.toml`.

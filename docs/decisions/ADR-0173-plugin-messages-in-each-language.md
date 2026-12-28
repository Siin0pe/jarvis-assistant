# ADR-0173: Plugin messages in each language

- Status: Proposed, amended by [ADR-0175](ADR-0175-i18n-catalogues-and-language-tables.md)
- Date: 2026-12-28
- Ticket: JAR-714
- Amends: [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md)

## Context

[ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) gave a tool's summary and a plugin's notice an English and a French text, chosen by the core. Three plugin messages stayed outside that: a setting's label was one plain string, a plugin's `description` was in French in most manifests, and `jarvis.reminders` and `jarvis.websearch` kept some user-facing sentences in Rust, mixed with the logic.

## Decision

1. **No new language channel**: a plugin still sends `{ en, fr }` pairs (`Localized`) for the core to choose, and reads `_meta["jarvis/lang"]` (`MCP_META_LANG`, [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md)) only for a link or request that depends on the language.
2. **A setting's label is a `Localized` pair** (`SettingDecl.label`): a manifest writes `label = { en = "E-mail address", fr = "Adresse mail" }`, both texts must be non-blank, and the HUD picks the settings' language. A plain-string label is refused.
3. **A plugin's `description` is in English**, the repository's language, in every settings language; it is also the line the model reads for a plugin that is off (`agent/prompt.rs`).
4. **The Rust words a plugin shows the user live in a `words` module per plugin** (`plugins/reminders/src/words.rs`, `plugins/websearch/src/words.rs`), chosen by an exhaustive `match` on `Lang`; adding a language adds a variant, a field in `Localized` and `ToolLabel`, and translations, without touching the logic.
5. **A plugin window looks its language up in its `fr`/`en` table** with the plugin's existing fallback, instead of a ternary between two constants.
6. **`PROTOCOL_VERSION` is 77**; each plugin whose manifest changes raises its `version`, and `PLUGIN_API` stays `"1"`.

## Consequences

- A third-party manifest with a plain-string setting label is refused: every plugin of this repository writes pairs in the same change.
- A plugin's description shown in « Fonctions » and in the prompt for an off plugin is English, whatever the settings' language.
- Texts read by the model (tool descriptions, results, errors such as `jarvis.office`'s) stay in English and out of scope.
- Adding a language needs a variant of `Lang`, a field in `Localized` and `ToolLabel`, the HUD's language choices, the `words` modules, the windows' tables and the manifests.

## Sources

- [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md), [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md), [ADR-0006](ADR-0006-typescript-bindings-ts-rs.md).
- `crates/jarvis-protocol/src/plugin/settings.rs`, `crates/jarvis-protocol/src/tool.rs`, `crates/jarvis-shell/src/lib/settings/PluginSettingsForm.svelte`, `crates/jarvis-core/src/agent/prompt.rs`.

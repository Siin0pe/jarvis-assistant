# ADR-0169: Turn language carried in MCP tool call metadata

- Status: Proposed; the Wikipedia fallback of point 2 superseded by [ADR-0202](ADR-0202-one-search-try-and-api-answers-as-they-come.md), the web search language rule of point 2 by [ADR-0208](ADR-0208-missing-choice-asked-not-guessed.md)
- Date: 2026-12-28
- Tickets: JAR-705
- Amends: [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) (a plugin never knows the language in use) and [ADR-0046](ADR-0046-plugin-servers-client.md) (tool call `_meta` carries `jarvis/lang` beside `jarvis/turnId`)

## Context

[ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) kept every plugin unaware of the language in use by having manifests and notices carry `{ en, fr }` pairs for the core to pick from. That covers summaries, labels, suggestions, notices and `jarvis/answer`, but not a tool whose own external request or returned `resource_link` depends on the language: `jarvis.websearch` sent `Accept-Language: fr-FR,fr;q=0.9,en;q=0.8`, fell back to `fr.wikipedia.org`, and wrote a French browser link even when the user chose English.

Three alternatives were considered and rejected:
- Adding a `language` argument filled by the model: the model can omit it or pass the wrong language.
- Passing the language in the plugin's environment at startup: changing the language setting would require restarting every plugin.
- Adding a field to `ToolCall`: `ToolCall` crosses the HUD wire protocol and is constructed in many places.

## Decision

1. **Every `tools/call` carries the turn's language in `_meta["jarvis/lang"]`** (`MCP_META_LANG`, `"fr"` or `"en"` from `Lang::code`), placed beside `_meta["jarvis/turnId"]` (`convert.rs`). `ToolExecutor::call` and `McpSession::call` take `lang: Lang`, given `turn.lang` during a turn (which follows the settings' language, [ADR-0090](ADR-0090-recognition-in-the-settings-language.md)) and the caller's `lang` for unseen reads (`agent/outside_turn.rs`). Background calls outside any turn (a connected source's line, `object`) keep no language.
2. **`jarvis.websearch` follows `_meta["jarvis/lang"]`**: `Accept-Language` (`fr-FR,fr;q=0.9,en;q=0.8` for French, `en-US,en;q=0.9` for English), Wikipedia fallback (`fr.wikipedia.org` or `en.wikipedia.org`), and the browser fallback `resource_link` title and description. When `_meta["jarvis/lang"]` is absent or unreadable (for example from a standalone MCP client), the plugin defaults to French.
3. **Manifest summaries, labels, suggestions, notices and `jarvis/answer` remain `{ en, fr }` pairs** chosen by the core ([ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md), [ADR-0166](ADR-0166-answer-written-by-a-plugin.md)); only a tool whose external request or returned link depends on the language reads `_meta["jarvis/lang"]`.

## Consequences

- Changing the language setting takes effect on the next turn with no plugin restart.
- `PROTOCOL_VERSION` and `ToolCall` stay unchanged: nothing changes on the HUD wire.
- `jarvis-websearch` depends on `jarvis-protocol` as a normal dependency (`Lang`, `MCP_META_LANG`).
- Any future plugin that needs the turn's language reads `context.meta.get(MCP_META_LANG)` with no core change.

## Sources

- [ADR-0046](ADR-0046-plugin-servers-client.md), [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md), [ADR-0090](ADR-0090-recognition-in-the-settings-language.md).
- `crates/jarvis-protocol/src/tool.rs`, `crates/jarvis-plugins/src/convert.rs`.

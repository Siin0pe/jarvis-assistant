# ADR-0082: Tool summaries and plugin notices in each language

- Status: Proposed, amended by [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md), [ADR-0173](ADR-0173-plugin-messages-in-each-language.md) and [ADR-0175](ADR-0175-i18n-catalogues-and-language-tables.md)
- Date: 2026-12-12
- Ticket: JAR-338
- Amends: [ADR-0059](ADR-0059-stop-keys-and-readable-setting-card.md) point 3 and [ADR-0079](ADR-0079-announcement-written-to-be-heard.md) point 1 (a tool with no template said by its French label)

## Context

[ADR-0064](ADR-0064-tool-labels.md) gave each tool a label in English and French and left the summaries in French. The card, the plan's announcement and the history show the summary, so an English turn showed French sentences, and [ADR-0059](ADR-0059-stop-keys-and-readable-setting-card.md) point 3 announced a plan in French as soon as one step was not a `settings.set`. A plugin's notice (a reminder) was French too: the plugin does not know the language of the settings.

## Decision

- A tool's `summary` is a pair, `summary = { en = "Delete {/path}", fr = "Supprimer {/path}" }`, of the same type as a notice's texts (`Localized`). Each language is a template checked on its own, and none may be blank: the manifest is refused otherwise.
- The permission gate fills the summary of the card and the step as Jarvis says it in the turn's language (`PlanFacts::lang`), the protected folders they name included; a tool with no template is said by its label in that language. The plan's announcement is in that language, whatever its steps.
- A summary names what the step acts on, never an identifier the user did not choose (`{/quizId}`). A test reads every manifest of the repository for that and for a summary written in one language only.
- A plugin's notice carries its text and its buttons' labels in each language (`PluginNotice`, `PluginNoticeAction`). The core shows the language in force (`EventBus::language()`, from the recorded start and each `settings.changed`, JAR-669), as for the plugin host's own notices. Each language is held to the 300 characters.
- `PROTOCOL_VERSION` is 38.

## Consequences

- A manifest with a plain-string `summary`, and a plugin that sends a notice with a plain-string `text`, are refused: every plugin of this repository is updated in the same change.
- A recorded turn keeps the summary in the language it was shown in.
- A plugin's name and description in the settings, and a plugin's own result texts, stay in one language.

## Sources

- [ADR-0064](ADR-0064-tool-labels.md), [ADR-0059](ADR-0059-stop-keys-and-readable-setting-card.md), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md).

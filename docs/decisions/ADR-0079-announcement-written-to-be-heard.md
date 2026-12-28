# ADR-0079: The plan's announcement is written to be heard, apart from the card

- Status: Accepted
- Amended by: [ADR-0157](ADR-0157-card-answered-by-voice.md) (point 3: the question ends on « , je le fais ? »); [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md): only plans asking confirmation (`needs_validation`) are read aloud; allowed plans stay on the HUD
- Date: 2026-12-12
- Ticket: JAR-335
- Amends: [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md) point 1 (the announcement was built from the card's summaries) and [ADR-0059](ADR-0059-stop-keys-and-readable-setting-card.md) point 2 (the announcement gave the value before)

## Context

The plan's announcement (`ToolPlan::announcement`) is read aloud, while the card shows what runs: canonical paths, and both values of a setting. A sentence meant for the ear and a card meant for the eye need different words.

## Decision

1. The gate writes the announcement apart from the summaries, from the same tool templates and canonical arguments: an argument the tool's manifest declares as a path (`paths`) is said by its last name, the file or the folder; a protected folder taken along is named the same way. A tool with no template is said by its label, in the turn's language since [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md).
2. A `settings.set` is said by the setting's name and its new value in words (« passer le réglage écoute après une réponse à 30 secondes »); the value before stays on the card.
3. The sentence ends on « , je le fais ? » (« , shall I? »; « , d'accord ? » before ADR-0157) when a call of the step waits for a card, on a full stop when the step runs at once.
4. Keys are written as the HUD writes them (`Ctrl+Maj+S`, `listening.ts`), on the card and in the notice; the notice of a change says « J'ai passé le réglage … de … à … ».
5. The card is unchanged: it still shows the whole path and both values (ADR-0007: what is validated is what runs).

## Consequences

- What the voice says and what the card shows can differ: a validation is made on the card, which keeps every detail.
- Two files with the same name in two folders sound the same; the card tells them apart.
- The core names the Super key « Super » on every system, where the HUD says « Win » or « Cmd »: the core names no system outside a per-system module (JAR-290).

## Sources

- Project specification, §6.6.
- [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), [ADR-0059](ADR-0059-stop-keys-and-readable-setting-card.md).

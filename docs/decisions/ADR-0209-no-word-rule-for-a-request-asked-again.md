# ADR-0209: No word rule for a request asked again

- Status: Proposed
- Date: 2026-12-30
- Tickets: JAR-835
- Amends: point 1 of [ADR-0193](ADR-0193-remove-follow-up-cues-and-relink-verbs.md)

## Context

The core compared each request with the earlier ones by word lists and stems. A request taking one up got a note saying the answers above may be out of date, and the same words left the earlier turn out of the messages.

## Decision

Those rules and the note are removed, with no replacement: `Exchange::taken_up_by`, `STEM_CHARS`, `COMMON` and `REPLY_WORDS` go. Every earlier turn stays in the messages, within the context budget. A past result is still read as « Done. », but for the ids and names it keeps (ADR-0180, ADR-0184), so none of them passes for one read now.

## Consequences

- A request asked again may get the earlier answer: the right tool was called 153 times of 220 without the rules, against 217 with them ([the measure](../research/core-and-model.md)).
- A language needs no word of thanks, opener or common word for the history.

## Sources

- JAR-835.
- [The measure](../research/core-and-model.md).

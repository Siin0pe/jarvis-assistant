# ADR-0205: The end silence alone ends an utterance

- Status: Proposed; point 2 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-30
- Ticket: JAR-818
- Supersedes: point 1 of [ADR-0133](ADR-0133-unfinished-requests.md)

## Context

An utterance that stopped on a hesitation or an open word waited longer than any other, from a word list per language. The developer decided on 30 December 2026 to remove the lists, with no replacement and no measure.

## Decision

1. **`EndpointSettings::end_silence` alone ends an utterance with text**, whatever its last word.
2. **The rest of ADR-0133 stays**: the core still joins the rest of a closed request to it.

## Consequences

- A hesitating sentence is cut earlier: on synthetic French, 2 requests of 30 reach the model whole, against 19 ([stt-bench.md](../research/stt-bench.md), « A sentence cut by a hesitation »). The join of point 2 of ADR-0133 takes up those resumed in time.
- Over a card, « oui, euh » is read as « oui » after the end silence: a refusal said after it comes too late.

## Sources

- JAR-818.
- [ADR-0133](ADR-0133-unfinished-requests.md).

# ADR-0144: A sentence is spoken alone, at once

- Status: Accepted
- Date: 2026-12-24
- Tickets: JAR-621
- Supersedes: the part of [ADR-0042](ADR-0042-pocket-tts-voices.md) that keeps `min_sentence_chars` until Pocket is measured. Its rule on threads stays.

## Context

The sentence queue could hold a sentence shorter than `min_sentence_chars` and speak it with the next one. [ADR-0032](ADR-0032-speech-synthesis-voices.md) measured that joining adds 500 to 700 ms to the first sound and set the value to 0, which the application always passed.

## Decision

The setting is removed, with the bench's `--min-sentence-chars`. Each sentence goes to synthesis alone, as soon as the queue has it. A blank sentence is skipped and keeps its index in the turn.

## Consequences

Joining is not measured again with Pocket. To measure it, take `ShortSentences` back from git: commit `9e2ca7d0` has it.

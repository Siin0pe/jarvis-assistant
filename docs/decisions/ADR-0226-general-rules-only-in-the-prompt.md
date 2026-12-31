# ADR-0226: The system prompt keeps general rules only

- Status: Proposed; supersedes the order of point 1 of [ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md), the note on files opened earlier in [ADR-0126](ADR-0126-attached-files.md) and [ADR-0222](ADR-0222-model-opens-attached-files.md), « the rule stands » in point 2 of [ADR-0108](ADR-0108-slow-tool-says-its-wait.md), and the prompt's part in point 2 of [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md)
- Date: 2026-12-31
- Ticket: JAR-889

## Context

The system prompt and the request had gathered instructions, each added after one miss: on a sentence, a tool or a job. The developer asked for them to be removed, with no replacement and no measure.

## Decision

1. **The system prompt says who Jarvis is, the language, the time zone, the state and general rules.** The general rules: answers are brief, only a tool call acts and nothing is claimed without one, calls that form one plan are asked together, and no tool name is written in an answer. The state is the lists of skills, of the plugins that are off and of the accounts, each under a heading with no order.
2. **A request gets no note on the files an earlier one opened.**
3. **What protects stays in the code**: the permissions, the confirmations before writing, the blocked addresses, the card on an earlier object, the 12 steps and the stop on repetition.

## Consequences

- A fault that a removed instruction caught may come back: a part of a request left undone, a step announced and not taken, a preference not kept, the instructions recited, a plugin or an account not offered, a connection or a screen made up, or a follow-up on a file answered without reading it.
- Nothing was measured.

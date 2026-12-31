# ADR-0171: Remove keyword guesses for figures and hidden opening sentences

- Status: Proposed; completed by [ADR-0193](ADR-0193-remove-follow-up-cues-and-relink-verbs.md); the last sentence of point 3 superseded by [ADR-0198](ADR-0198-no-live-data-field.md); claim detection in point 3 superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-28
- Ticket: JAR-717
- Supersedes: [ADR-0153](ADR-0153-narrated-steps-and-disproved-refusals.md)
- Amends: the calculation retry sentence of point 7 of [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md)

## Context

Three rules guessed from keywords what the model was about to say or should call: a live figure (weather, prices, rates: `agent/live.rs`), a calculation (`agent/calculation.rs`), and hidden opening sentences that announce or refuse a step (`agent/claims/filler.rs`, `agent/run/said/filler.rs`, ADR-0153). Each missed requests in other words, triggered on unrelated ones, and added hidden state to the step text and the turn's retry.

On 28 December 2026 the developer decided to remove these guesses, knowing what is lost.

## Decision

1. **Remove the live-figure and calculation guesses**: `agent/live.rs`, `agent/calculation.rs`, the `Checking` and `Counting` retry states, the honest notice for a figure given from memory, and the tests of these rules. The model receives the request as any other and may answer from memory or call a tool.
2. **Remove the hidden opening-sentence filter**: `agent/claims/filler.rs`, `agent/run/said/filler.rs`, their `Opening` and `Lead` types, and the tests of the filter.
3. **Keep what does not guess intent**: claim detection and its single second try (`claims::claim`, `agent/claims.rs`), the awaited-answer handling, and the rule that drops text waited for before or between tool calls (ADR-0118). The `liveData` manifest policy stays on the gate and in the protocol; the loop no longer reads it to guess a request.
4. **The rest of the cleanup stays on the ticket**: the follow-up window cues (`listen/follow_up*`) and the « pas maintenant » verbs for account linking (`agent/run/declined.rs`) are removed by the open pull requests that hold their files.

## Consequences

- A parasite opening sentence (« Je charge les outils… », « Je n'ai pas accès… ») may be shown or spoken before a tool call or an answer.
- A price, a rate, the weather or a sum may be given from memory when the model calls no tool.
- The core guesses fewer intentions from words and carries fewer hidden states in `StepText` and `Retry`.
- Not measured: how often the model wrote the removed forms.

## Sources

- JAR-717.
- [ADR-0153](ADR-0153-narrated-steps-and-disproved-refusals.md), [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md).

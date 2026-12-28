# ADR-0153: Narrated steps and disproved refusals are neither said nor shown

- Status: Superseded by [ADR-0170](ADR-0170-remove-keyword-guesses.md)
- Date: 2026-12-25
- Ticket: JAR-499
- Amends: [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md), decision 2

## Context

Jarvis says « Je charge les outils nécessaires… », then « Je n'ai pas accès aux deux derniers emails… », then the two e-mails. ADR-0118 drops what waits when a step calls a tool, but a whole sentence the model writes before the call has already gone out, and nothing looks at what opens the answer.

## Decision

A filter in `StepText` (`agent/run/said/filler.rs`, rules in `agent/claims/filler.rs`) drops text only when it is sure; in doubt the text goes out.

1. **The sentences that open a step by announcing or refusing wait** for the first other sentence or the step's end. The openings are those of `ANNOUNCEMENTS` and `REFUSAL_CLAIMS`, read as they are, and « je charge », « je récupère » and « un instant », which only the filter knows: the second try does not change.
2. **A step that calls tools drops them**, as nothing is said before a tool.
3. **An answer drops them only after calls that all succeeded** (none failed, refused, set aside, malformed or without room to load): a sentence about loading tools (a verb of loading and « outil » or « tool »), when another sentence follows; an announcement, when a « Voici » or « Voilà » sentence with a determiner and ending with « : » follows; « je n'ai pas accès à X », when what that sentence presents, up to « de », « sur », « qui » and the like, holds every word of X.
4. **Everything else is said**: a sentence alone in its answer, a question, a sentence with a colon, one that waits for the user, an announcement that tells a limit (« ne », « pas », « mais », « seulement », « sauf », « sans », "only" and the like), an answer cut at its length limit, the wrap-up after the last step.
5. **The model keeps its whole text**; the display, the voice and the history get the filtered one. The system prompt does not change.

## Consequences

- An answer that opens with one of these sentences waits for its second sentence before its first word (ENF-01). Other answers wait for nothing more.
- A true refusal written right before a tool call is not said; the answer after the tool tells what it found.
- A refusal or an announcement worded otherwise is still said.
- Not measured: how often the model writes these forms. The « tu » form and the tools bench stay with JAR-499.

## Sources

- JAR-499 (acceptance test of beta 8).
- [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md).

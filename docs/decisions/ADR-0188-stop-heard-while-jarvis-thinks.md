# ADR-0188: A stop heard while Jarvis thinks ends the turn before its transcript

- Status: Proposed; the immediate stop lexicon is « stop » alone per [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md); the join of point 4 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-29
- Ticket: JAR-657
- Extends: [ADR-0043](ADR-0043-listening-thread-recognizer-and-barge-in.md) (interruption from the partial text) and [ADR-0165](ADR-0165-non-blocking-turn-interruption.md) (how a turn is closed)

## Context

The listening thread cuts on a partial transcript only while Jarvis's voice sounds (ADR-0043). While he thinks, « stop » waits for the end of the utterance. The listening thread is told when a turn ends, never when one starts, and a turn that makes no sound is not even told to end there.

## Decision

1. **The core tells the voice which turn runs** (`VoiceLink::turn_started`). An utterance keeps the turn that ran when its speech started.
2. **A new voice event, `voice.stop_heard`**, carries that turn and the speech start. It is sent once per utterance when, with the gate open and Jarvis silent, the partial text of the user's words opens on a stop phrase of the protocol's lexicon, Jarvis's name alone before it. The last word of a partial text may be half of a longer one (« arrête » of « arrêter », « chut » of « chute »), so a stop that ends the text counts only when that word is « stop »; any other waits for one more word, or for `voice.final`. It is not `voice.bargein`, which targets the current turn.
3. **The core ignores it** when that turn has ended or been replaced, when it started after the speech, or while a validation card waits.
4. **It cuts the turn as by hand**: the utterance is not joined to the stopped request ([ADR-0133](ADR-0133-unfinished-requests.md), point 4). The core marks the utterance as said to Jarvis and awaits its transcript (`TRANSCRIPT_WAIT`), so the turn's end does not take Jarvis back to rest.
5. **The transcript follows the usual path**: « stop » alone is the direct command, « arrête le minuteur » is a request with its whole text.

## Consequences

- « Arrête le minuteur » said while Jarvis thinks drops the answer under way, then runs as a request.
- With Jarvis silent there is no echo to fear, so every stop phrase counts at the head of the sentence, « arrête » and « attends » included, once a word follows it. A hesitation before it is not skipped.
- A short « stop » often gives no partial text: it then acts at `voice.final`, as before.
- `jarvis-bench recordings` counts the stops missed and wrong. The measure on recordings was not run when this was written.
- `PROTOCOL_VERSION` does not change: `VoiceEvent` has no TypeScript binding.

## Alternatives considered

- **Judge `voice.partial` in the core.** It has neither the speech start nor Jarvis's echo.
- **Send `voice.bargein`.** It has no turn, so a late one would cut the next request.

## Sources

- Project specification, §6.2 (turn interruption < 200 ms).
- `crates/jarvis-voice/src/service/hearing/silent_turn.rs`, `crates/jarvis-core/src/orchestrator/interrupt.rs`, `crates/jarvis-protocol/src/stop_words.rs`.

# ADR-0118: Turn speech pacing — one opening phrase on long tasks, silence on short ones, stale announcements dropped

- Status: Accepted; the claim of point 2 superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md), the rest of point 2 by [ADR-0228](ADR-0228-the-answer-is-what-the-model-wrote.md)
- Date: 2026-12-20
- Ticket: JAR-450
- Amends: [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), [ADR-0031](ADR-0031-wait-announcement.md), [ADR-0079](ADR-0079-announcement-written-to-be-heard.md), [ADR-0108](ADR-0108-slow-tool-says-its-wait.md)
- Amended by: [ADR-0153](ADR-0153-narrated-steps-and-disproved-refusals.md) (superseded by [ADR-0171](ADR-0171-remove-keyword-guesses.md)): a whole sentence that announces or refuses no longer goes out before a tool call; [ADR-0192](ADR-0192-no-spoken-wait-sentence.md): only a slow tool's sentence opens a long task; [ADR-0226](ADR-0226-general-rules-only-in-the-prompt.md): the prompt no longer asks to write nothing between two tool calls

## Context

In beta 8 testing, multi-tool turns felt sluggish and out of sync with the user: Jarvis queued a « Je vais … » announcement for every non-read-only `ToolPlan`, even when no confirmation card was needed, and the model could also release text before or between tool calls. Because local tool execution finishes in milliseconds while speech synthesis queues FIFO sentences taking seconds to play, Jarvis recited « Je vais … » sentences after all tools had already finished, delaying the actual answer.

Meanwhile, the long-task wait announcement ([ADR-0031](ADR-0031-wait-announcement.md)) and slow-tool sentence ([ADR-0108](ADR-0108-slow-tool-says-its-wait.md)) only published `Event::Notice` and were never handed to `VoiceLink`, and `Speaker` had no mechanism to drop a queued wait announcement that became stale before playback started.

## Decision

1. **Only plans asking for confirmation are spoken aloud.** `ToolPlan::asks_validation()` checks whether any step carries `needs_validation`. Allowed plans (`asks_validation() == false`) are still published as `Event::ToolPlan` so the HUD displays the steps, but `Relay::on_seen` neither speaks them nor suppresses the long-task wait announcement. Confirmation cards (`asks_validation() == true`) are still spoken aloud and recorded once heard (`Said::heard_plans`) so spoken « oui » continues to work ([ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)).
2. **No model text before or between tool calls.** In `StepText` (`agent/run/said.rs`), a watched claim followed by tool calls (`StepEnd::Calls`) is dropped rather than spoken; once a tool has run in a turn (`acted == true`), text is held in `Release::UntilSentence` until its first sentence closes, then streams, and what still waited when another tool call follows is dropped. Holding the whole answer until the step ends was refused: the first word after every tool would wait for the whole answer (ENF-01). A full sentence the model writes between two tools therefore goes out; the prompt asks it to write nothing there. Direct answers without tools still stream from the first token (ENF-01). The system prompt is unchanged.
3. **One opening phrase on long tasks, spoken by the core.** When a turn exceeds `SPOKEN_AFTER` (6 s, [ADR-0031](ADR-0031-wait-announcement.md)) without answer text or starts a `slow` tool (`EngineEvent::ToolSlow`, [ADR-0108](ADR-0108-slow-tool-says-its-wait.md)), `Relay::announce` both publishes the HUD notice and queues the phrase through `VoiceLink::speak_while` once per turn (the slow tool's sentence if present, else « Je m'en occupe. » / « I'm on it. »).
4. **Stale announcements are dropped before playback begins.** `VoiceLink::speak_while` carries a `CancellationToken` (`still_relevant`) into `Speaker::speak_while`. `Relay` cancels that token (and closes the HUD notice) as soon as the slow tool returns (`ToolResult`), answer text begins (`TextDelta`), a confirmation card opens, or the turn ends. `Speaker` skips synthesis and playback if `still_relevant` is already cancelled before the sentence's first audio sample plays, without cutting an announcement that has already started sounding and without disturbing `TtsSentence` index alignment.

## Consequences

- A short turn with one or several allowed tools speaks only the final answer.
- A long multi-tool turn speaks at most one opening phrase, then the final answer.
- A confirmation card is still announced aloud before the question, preserving [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md).
- After a tool has run, the final answer waits until the model finishes that step before its first word starts synthesizing (a few hundred milliseconds on short spoken replies) in exchange for guaranteeing zero words between two tools.
- `VoiceLink` gains `speak_while` with a default implementation (pure Rust port; no wire or TypeScript protocol change).

## Sources

- JAR-450 (beta 8 user feedback).
- [ADR-0031](ADR-0031-wait-announcement.md), [ADR-0079](ADR-0079-announcement-written-to-be-heard.md), [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), [ADR-0108](ADR-0108-slow-tool-says-its-wait.md).

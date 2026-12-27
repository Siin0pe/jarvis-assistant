# ADR-0165: Non-blocking turn interruption

- Status: Proposed; supersedes points 2 and 3 of [ADR-0016](ADR-0016-orchestrator-and-event-bus.md)
- Date: 2026-12-26
- Tickets: JAR-650

## Context

Under [ADR-0016](ADR-0016-orchestrator-and-event-bus.md) (points 2 and 3), interrupting a turn held `Orchestrator::running` while awaiting the old turn's task (`task.await`), then called `VoiceLink::stop` a second time. When a tool or engine takes time to unwind after cancellation—or hangs—any new request, « stop » or barge-in waits behind it, violating the 200 ms interruption budget (spec §6.2), and holding the lock across that wait was the sole exception to the lock rule in `docs/rules/concurrency.md`.

## Decision

1. **The core closes an interrupted turn itself and starts the next without waiting.** `Orchestrator::stop` cancels the turn's token, closes any open validation card for that turn (`Cards::close_turn`), silences the voice for that turn (`VoiceLink::stop_turn`), closes the turn as `TurnStatus::Interrupted` under the session lock (`TurnLog::end`), and hands the old task to a draining `TaskTracker` (`Orchestrator::draining`) without awaiting it. `Orchestrator::running` is no longer held across the old task's exit.
2. **One winner closes each turn; late writes are ignored by turn id.** Checking whether the turn is still open, recording its final status and latency, and publishing `turn.ended` happen in one hold of the session lock (`Shared` / `TurnLog::end`). Whether a turn ends by interruption, normally or by a panic in its relay task (handled by the guard task), `turn.ended` is published once and strictly before the next `turn.started`. Any late text delta, tool call, tool result, notice, plan/card (`PermissionGate::review`, `OpenCards::ask`), or telemetry measure (`Shared::timed`, `Shared::first_token`, `Shared::measured`) from a closed or cancelled turn is ignored.
3. **Listening tracks the running turn by id.** `ListenController::on_turn_started` and `ListenController::on_turn_ended` take the `TurnId`, so a late end from an earlier turn never clears a newer running turn or opens a follow-up window prematurely.
4. **No second `voice.stop()`; the voice keeps the stopped turn silent until it drains.** A second `voice.stop()` after the old task ends would cut the next turn's answer. Instead, `VoiceLink::stop_turn` (`Speaker::stop_turn`) stops current playback (spec §6.1, < 100 ms) and records the turn as silenced in the speaker's queue even before its very first sentence arrives, dropping any late sentence until the draining task finishes and the core calls `VoiceLink::release_turn`. It is not `VoiceLink::end_turn`: the end of a turn that made no sound ends whatever still sounds ([ADR-0157](ADR-0157-card-answered-by-voice.md)), and by then it is the next turn that speaks.
5. **Lifecycle boundaries still wait for draining tasks.** Operations that replace the model or conversation, install an update or quit (`interrupt_for_change` for `profile.select`, `history.resume` and `history.delete`; `close_session` including shutdown; `Turns::between_turns` for `update.install`; and model-requested profile switches) await `Orchestrator::wait_draining` before proceeding. A restart of the model server for a changed setting (`BetweenAnswers::between_answers`) does not: it can cut only a request already cancelled.

## Consequences

- A new request or « stop » completes within 200 ms even if an interrupted engine or tool refuses to finish, unless a change of point 5 is waiting for that task: `interrupt_for_change` and `close_session` keep the running lock while it drains, so no turn starts on a conversation or a model about to be replaced. A profile switch the model asked for waits without the lock.
- The lock exception in `docs/rules/concurrency.md` is removed.
- Every state write, event publication, card opening, voice queue entry and listening hook tied to a turn must carry and check the turn's id so a draining task cannot leak into the session or the next turn.
- A hung engine task remains tracked until it exits, so a subsequent profile switch, session change, update install or quit waits for it as before.

## Sources

- Project specification, §6.1 (speech stops < 100 ms), §6.2 (turn interruption < 200 ms), ENF-10.
- [ADR-0016](ADR-0016-orchestrator-and-event-bus.md) (points 2 and 3, superseded here).
- [Concurrency and cancellation](../rules/concurrency.md).

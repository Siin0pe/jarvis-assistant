# ADR-0127: « Arrêter » silences Jarvis, then pauses listening

- Status: Proposed
- Date: 2026-12-23
- Ticket: JAR-508
- Supplements: point 3 of [ADR-0083](ADR-0083-rest-and-pause-on-request.md), with one more source of a pause

## Context

« Arrêter », beside the keyboard entry, sent `turn.interrupt` and showed only while a turn ran. The voice can outlast its turn (the last sentences of an answer), and then nothing on the main screen stopped it. After the click, a follow-up window opened: what the user said next, to someone else, could start a turn.

The barge-in had an order problem of its own: the core changed its listening before it silenced the voice, so a listening transition under way, or a turn being replaced, delayed the silence.

## Decision

1. **The voice stops first, everywhere the user interrupts.** On `voice.bargein` the core calls the voice's `stop` before it waits for anything. « Arrêter » sends `turn.interrupt` (or `speech.stop` when only the voice still sounds) before `listen.pause`.
2. **« Arrêter » then pauses listening** and keeps the conversation: « Jarvis », the shortcut or the orb's menu resumes it. At rest there is nothing to pause, and Jarvis stays at rest. The pause is sent even when the first command is refused, and that refusal stays shown.
3. **It shows while a turn runs, while Jarvis speaks and while he listens.**
4. **Saying « stop » is unchanged**: it silences Jarvis and keeps the follow-up window open. So is the follow-up after an ordinary answer ([ADR-0097](ADR-0097-follow-up-hears-every-reply.md)).

## Consequences

- One click makes Jarvis silent and deaf until he is called; a user who wanted only to cut the answer and go on talking says « stop » or « Jarvis ».
- « Arrêter » is on screen more often: during each listening window too.
- « Arrêter » is two commands: if the core is lost between them, the voice is silent and listening goes on.
- The time gained on a barge-in is not measured on the reference machine. A test holds a listening transition and checks that the voice is silenced meanwhile.

## Sources

- `ListenController::on_barge_in` waits for the lock a transition holds; `Orchestrator::interrupt_held` waits for the lock a replaced turn holds, up to the engine's 200 ms ([ADR-0016](ADR-0016-orchestrator-and-event-bus.md)).

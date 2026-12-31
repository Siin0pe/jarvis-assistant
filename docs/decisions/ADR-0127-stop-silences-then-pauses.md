# ADR-0127: « Arrêter » silences Jarvis, then pauses listening

- Status: Proposed
- Date: 2026-12-23
- Ticket: JAR-508
- Supplements: point 3 of [ADR-0083](ADR-0083-rest-and-pause-on-request.md), with one more source of a pause

## Context

« Arrêter », beside the keyboard entry, sent `turn.interrupt` and showed only while a turn ran. The voice can outlast its turn (the last sentences of an answer), and then nothing on the main screen stopped it. After the click, a follow-up window opened: what the user said next, to someone else, could start a turn.

The barge-in had an order problem of its own: the core changed its listening before it silenced the voice, so a listening transition under way delayed the silence.

## Decision

1. **The voice stops first on a barge-in and on « Arrêter ».** On `voice.bargein` and `conversation.suspend` the core calls the voice's `stop` before it waits for anything. The other two interruptions name a turn, and wait to know that it is the one running: « stop », said over a turn, never cuts a later one, and `turn.interrupt` does nothing to a turn already over.
2. **« Arrêter » is one command of the core, `conversation.suspend`**: it silences Jarvis, pauses listening, then interrupts the turn that runs, and keeps the conversation. Listening pauses before the turn ends, so nothing said meanwhile starts another. « Jarvis », the shortcut or the orb's menu resumes it. At rest there is nothing to pause, and Jarvis stays at rest.
3. **It shows while a turn runs, while Jarvis speaks and while he listens.** When he only listens there is no answer to stop, so the button reads « Mettre l'écoute en pause », as in the orb's menu.
4. **Saying « stop » is unchanged**: it silences Jarvis and keeps the follow-up window open. So is the follow-up after an ordinary answer ([ADR-0097](ADR-0097-follow-up-hears-every-reply.md)).

## Consequences

- One click makes Jarvis silent and deaf until he is called; a user who wanted only to cut the answer and go on talking says « stop » or « Jarvis ».
- The button is on screen more often: during each listening window too.
- `conversation.suspend` names no turn: a click that races a new request stops that request too.
- `PROTOCOL_VERSION` becomes 63. Plugin widgets and the orb's window may not send the command.
- The time gained on a barge-in is not measured on the reference machine. A test holds a listening transition and checks that the voice is silenced meanwhile.

## Sources

- `ListenController::on_barge_in` waits for the lock a transition holds. `Orchestrator::interrupt_current` waits for the turn to end, up to the engine's 200 ms ([ADR-0016](ADR-0016-orchestrator-and-event-bus.md)), and for an update being installed (`between_turns`).

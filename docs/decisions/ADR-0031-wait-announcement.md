# ADR-0031: The wait of a slow turn is announced by the turn's relay

- Status: Accepted
- Amended by: [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md): spoken through `VoiceLink::speak_while` (« Je m'en occupe. » / « I'm on it. ») and dropped if stale before playback starts; only plans asking confirmation hush it; [ADR-0192](ADR-0192-no-spoken-wait-sentence.md): the spoken announcement is removed
- Date: 2026-12-06
- Tickets: JAR-115 (parent JAR-80)

## Context

A local model on a modest machine can take seconds before its first word, and a tool can take longer still. The user then hears nothing and cannot tell a slow answer from a lost request. JAR-80 asks that the orb show « je m'en occupe » without a word when a turn has given no text for a while or has called a tool, and that Jarvis say once, without cutting an answer, that it takes time. The specification gives no delay. Two were decided on 2026-12-05 (JAR-115) from ENF-01: 1.5 s, the median of the first word, for the silent announcement, and 6 s, twice its 90th percentile (3 s), for the spoken one.

The orchestrator's relay already reads every event of a turn's engine stream (ADR-0016). A plan announced by the permission gate (« Je vais … », spoken, maybe followed by a card that waits for the user) does not go through that stream: the gate publishes `tool.plan` on the bus itself.

## Decision

1. **Where**: in the turn's relay (`jarvis-core/src/orchestrator/turn.rs`), with the rules in `orchestrator/wait.rs` (`WaitAnnouncer`). The relay's loop waits, in this order, on the engine's stream, on a bus subscription taken before the engine starts, and on one timer moved to the next deadline (`tokio::time::Sleep::reset`, no new timer per event): a plan already on the bus when the spoken deadline comes turns it off first. The wait counts from the turn's start, taken where `turn.started` is published, not from when the relay's task first runs. The timers belong to the relay's task, so they end with the turn; a cancelled turn publishes no announcement while its engine ends (the token is checked before each one).
2. **Silent announcement**: a new event, `turn.working`, with no field. It is published 1.5 s after the turn's start or its last text when no text came since, and at once when a tool is called (`tool_use`) or a plan of the turn is announced (`tool.plan`), unless the orb shows it already. The next `turn.delta` or `turn.ended` ends it: the HUD derives the orb's state from the events (ADR-0005), so no « done waiting » event is needed. `PROTOCOL_VERSION` goes to 7.
3. **Spoken announcement**: once per turn, 6 s after the turn started, through `EventBus::notify_turn` (the notice carries the turn's id, ENF-10) with `Delivery::Spoken` (only `Shown` while the answers are not spoken, EF-14), in the turn's language. It is closed (`notice.closed`) at the first answer text or the turn's end, so no stale « ça prend du temps » stays on screen. It is off for the rest of the turn as soon as any answer text came (an answer under way is never cut), a plan of the turn was announced (Jarvis already said what it does, and a card may be waiting for the user), `speech.stop` silenced the turn (its hush token is read without the turn lock, so `speech.stop` never waits for a turn being replaced, and hushes the turn that was speaking), or the relay fell more than the bus keeps behind (`Lagged`: it cannot know what was said, so it fails closed).
4. **Why the bus, not the engine's stream**: carrying the plan as an `EngineEvent` would spare the relay its subscription, but it changes the `PlanGate` port and the `Engine` contract (`EngineEvent`'s doc says plans and cards do not go through the stream), owned by the permission gate's tickets; an event emitted before every review would also turn the spoken announcement off for a slow read-only tool, which announces no plan. The subscription is bounded to the first 6 s of a turn. The spoken announcement goes through `EventBus::notify`, as JAR-115's brief asks, rather than the turn's own sentences: the notice is what the HUD and the coming spoken notices (Notices) read.
5. **Clock**: the deadlines are read from tokio's clock, which the tests pause and move (`#[tokio::test(start_paused = true)]`, `tokio::time::pause`), and check to the millisecond. The core's `Clock` port gives the wall time for records; it has no timer, and tokio's paused clock is the timer source tokio documents for tests.

## Consequences

- The HUD (JAR-17 onwards) shows « je m'en occupe » on `turn.working`, until the next `turn.delta` or `turn.ended`; it holds no timer.
- A spoken notice is said by the voice once notices are spoken as turns of their own (Notices, `docs/architecture.md`, still planned); until then it is shown.
- A relay receives every event of the bus (a clone of each envelope) only while the spoken announcement may still come, at most 6 s, to see its plans; it drops the subscription once the announcement is said or off. A plan announced later shows `turn.working` through its tool calls instead.
- During a permission card the orb may show `turn.working`: the HUD shows the card first, since the turn then waits for the user.
- The two delays are in the numbers table of `AGENTS.md`, with their source.

## Sources

- JAR-115 and JAR-80 (Linear): the behaviour and the delays decided on 2026-12-05.
- Project specification, ENF-01 (first word heard), §6.2 (interruption within 200 ms), EF-14 (spoken answers).
- [tokio `time::pause`](https://docs.rs/tokio/latest/tokio/time/fn.pause.html) and [`Sleep::reset`](https://docs.rs/tokio/latest/tokio/time/struct.Sleep.html#method.reset).
- [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), [ADR-0027](ADR-0027-bounded-event-bus.md), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md).

# ADR-0016: Orchestrator and event bus

- Status: Accepted
- Date: 2026-12-04
- Tickets: JAR-47, JAR-6, JAR-43

## Context

The spec (§6.2, §6.7) asks the core to conduct each turn (engine, voice, HUD), to interrupt it within 200 ms, and to publish typed events with a turn id and a monotonic timestamp (ENF-10). The JAR-2 design fixes the envelope (`seq`, `tsMs`, `turnId`) and says a new request interrupts the running turn, whose `turn.ended` comes before the new `turn.started`. Sessions are persisted later (JAR-9).

## Decision

1. **`EventBus`** (`jarvis-core/src/events.rs`): each subscriber gets its own unbounded channel and **every** event, in `seq` order; numbering and sending happen under one short lock, with no wait inside. A subscriber that went away is dropped at the next event. No event is lost, so no buffer size had to be chosen; `seq` still lets a subscriber check it. `tokio::sync::broadcast` was set aside: a slow receiver loses the oldest values and gets `RecvError::Lagged`, and the HUD would miss parts of an answer.
2. **One turn at a time.** `Orchestrator::submit` interrupts the running turn and waits for its end before publishing the new `turn.started`. The async mutex around the running turn is held across that wait on purpose: the wait is the end of a cancelled turn, which the engine bounds (200 ms, ADR-0015), and the lock is what keeps two turns from overlapping. It is the only lock held across an `.await` in the core, which is what tokio's async mutex is for; the session, plain data, sits behind a `std` mutex, as tokio's docs advise.
3. **Interrupting** cancels the turn's token (model request and tools, ADR-0015), stops the voice at once (§6.1, 100 ms), waits for `turn.ended { interrupted }`, then stops the voice once more. The relay checks the token before each sentence it gives the voice, since one delta can complete several; the second stop cuts a sentence handed over just as the token fired. The partial answer stays in the turn, for the next one. Interrupting a turn already over does nothing.
4. **Voice**: the answer goes to `VoiceLink::speak` sentence by sentence (`SentenceSplitter`), in the turn's language, and **without its Markdown**, parsed with `pulldown-cmark` (headings, emphasis, links, images, quotes, code, HTML, rules); the filter only tracks what spans sentences (a code fence, emphasis left open): the HUD shows the text as written, the voice says plain sentences. The last words of an interrupted answer are not spoken. A voice error is logged and the turn goes on in text.
5. **`ui.show`** is offered to the model by the loop, which parses its arguments into a strict struct (`deny_unknown_fields`, ADR-0007) and opens only the four views its schema offers (orb, full screen, settings, history; a page for the settings only); the orchestrator publishes `ui.show { view }` when it relays the allowed call. The tool's contract sits in `jarvis-core/src/ui_show.rs`, read by both: the orchestrator knows the loop only through `Engine`.
6. **`model.health`**: `relay_model_health` publishes the server's current state, then each change, until the server is dropped.
7. **Session in memory** until JAR-9: the orchestrator keeps the current session and its turns; ids are UUID v7 (JAR-2 design). The profile of the next turns is set by `set_profile` (JAR-43).
8. **Module layout**: `orchestrator.rs` (API), `orchestrator/config.rs` (`OrchestratorConfig`), `orchestrator/state.rs` (the session, behind a `std` mutex never held across an `.await`), `orchestrator/turn.rs` (relaying one turn), `orchestrator/speech.rs` (text for the voice). No child module imports its parent.

## Consequences

- JAR-43 builds on `interrupt`, `set_profile`, the bus and `relay_model_health`; JAR-17 (HUD bridge) and JAR-11 (CLI) subscribe to the bus and call the orchestrator.
- `LatencyStats.firstWordMs` stays `None` until the voice reports `tts.started` (JAR-16); `firstTokenMs` and `totalMs` are measured.
- A stalled subscriber makes its own channel grow: subscribers (HUD bridge, CLI) must read continuously.
- Interruption of the real loop is tested under 200 ms (`tests/orchestrator.rs`), as JAR-6 asked.
- `TurnContext` takes the session by value (ADR-0015), so each turn clones the session once. JAR-9, which loads sessions from storage, is where the history passed to the engine gets its final shape.

## Sources

- Project specification, §5 (principle 6), §6.2, §6.7, ENF-10.
- JAR-2 design (Linear): event envelope, interruption order.
- [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md).
- [tokio `mpsc::unbounded_channel`](https://docs.rs/tokio/latest/tokio/sync/mpsc/fn.unbounded_channel.html): sending never waits.
- [tokio `sync::broadcast`](https://docs.rs/tokio/latest/tokio/sync/broadcast/index.html): lagging receivers lose values.
- [tokio `sync::Mutex`, "Which kind of mutex should you use?"](https://docs.rs/tokio/latest/tokio/sync/struct.Mutex.html).
- [`pulldown-cmark`](https://docs.rs/pulldown-cmark/0.13.6), the CommonMark parser used by rustdoc.

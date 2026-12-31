# ADR-0016: Orchestrator and event bus

- Status: Accepted; the `std` mutex superseded by [ADR-0018](ADR-0018-profile-manager.md); the unbounded channel per subscriber (point 1) superseded by [ADR-0027](ADR-0027-bounded-event-bus.md); in point 11, `orchestrator/utterance.rs` replaced by `jarvis-core/src/direct_command.rs` (JAR-113); the session in memory only (point 7) superseded by [ADR-0039](ADR-0039-session-manager.md), which records each turn; waiting for an interrupted turn's task and the second voice stop (points 2 and 3) superseded by [ADR-0165](ADR-0165-non-blocking-turn-interruption.md); the stop list of point 9 amended by [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md); « each tool by its label » in point 4 superseded by [ADR-0228](ADR-0228-the-answer-is-what-the-model-wrote.md)
- Date: 2026-12-04
- Tickets: JAR-47, JAR-6, JAR-43

## Context

The spec (§6.2, §6.7) asks the core to conduct each turn (engine, voice, HUD), to interrupt it within 200 ms, and to publish typed events with a turn id and a monotonic timestamp (ENF-10). The JAR-2 design fixes the envelope (`seq`, `tsMs`, `turnId`) and says a new request interrupts the running turn, whose `turn.ended` comes before the new `turn.started`. Sessions are persisted later (JAR-9).

## Decision

1. **`EventBus`** (`jarvis-core/src/events.rs`): each subscriber gets its own unbounded channel and **every** event, in `seq` order; numbering and sending happen under one short lock, with no wait inside. A subscriber that went away is dropped at the next event. No event is lost, so no buffer size had to be chosen; `seq` still lets a subscriber check it. `tokio::sync::broadcast` was set aside: a slow receiver loses the oldest values and gets `RecvError::Lagged`, and the HUD would miss parts of an answer.
2. **One turn at a time.** `Orchestrator::submit` interrupts the running turn and waits for its end before publishing the new `turn.started`. The async mutex around the running turn is held across that wait on purpose: the wait is the end of a cancelled turn, which the engine bounds (200 ms, ADR-0015), and the lock is what keeps two turns from overlapping. It is the only lock held across an `.await` in the core, which is what tokio's async mutex is for; the session, plain data, sits behind a `std` mutex, as tokio's docs advise.
3. **Interrupting** cancels the turn's token (model request and tools, ADR-0015), stops the voice at once (§6.1, 100 ms), waits for `turn.ended { interrupted }`, then stops the voice once more. The relay checks the token before each sentence it gives the voice, since one delta can complete several; the second stop cuts a sentence handed over just as the token fired. The partial answer stays in the turn, for the next one. Interrupting a turn already over does nothing. **Every turn ends with `turn.ended`**: a guard task awaits the turn's task, and if it panicked (tokio's `JoinError::is_panic`), cancels the engine and publishes `turn.ended { failed }`, so the HUD never waits for a turn that is gone. `futures`' `catch_unwind` was set aside: its docs advise against it outside executors, and it needs `AssertUnwindSafe`.
4. **Voice**: the answer goes to `VoiceLink::speak` sentence by sentence (`SentenceSplitter`), in the turn's language, and **without its Markdown**, parsed with `pulldown-cmark` (headings, emphasis, links, images, quotes, code, HTML, rules); the filter only tracks what spans sentences (a code fence, emphasis left open): the HUD shows the text with its marks hidden and each tool by its label, the voice says plain sentences. The last words of an interrupted answer are not spoken. A voice error is logged and the turn goes on in text.
5. **`ui.show`** is offered to the model by the loop, which parses its arguments into a strict struct (`deny_unknown_fields`, ADR-0007) and opens only the four views its schema offers (orb, full screen, settings, history; a page for the settings only); the orchestrator publishes `ui.show { view }` when it relays the allowed call. The tool's contract sits in `jarvis-core/src/ui_show.rs`, read by both: the orchestrator knows the loop only through `Engine`.
6. **`model.health`**: `relay_model_health` publishes the server's current state, then each change, until the server is dropped. While the last state is stopped, downloading, starting or down, `turn.submit` is refused with `model_unavailable`; ready and degraded accept it, and so does an unknown state.
7. **Session in memory** until JAR-9: the orchestrator keeps the current session and its turns; ids are UUID v7 (JAR-2 design).
8. **Profiles through a port.** The design has `Orchestrator → ProfileManager → ModelServer`: the orchestrator defines `Profiles` (`active`, `all`, `select`), which JAR-43's `ProfileManager` implements. Each turn reads the active profile there: there is no second copy to keep in step. `profile.select` first interrupts the running turn, as JAR-43 asks, then passes the switch on.
9. **Voice events** (`listen`): `voice.final` starts a spoken turn in its language; a **stop** (`voice.final` that is only « stop », « arrête », « tais-toi », « silence », « ça suffit », « stop it », « be quiet », « quiet », « enough », « that's enough », with or without « Jarvis » and punctuation, in either language) and `voice.bargein` interrupt the running turn, or stop the voice when an answer's end is still playing; a stop never reaches the model, which would answer it. `tts.started` / `tts.ended` publish `speech.state`; `tts.started` sets `firstWordMs`, measured from the end of speech for a spoken request (ENF-01) and from the turn's start for a typed one, and added to the session's turn when it comes after `turn.ended`. `voice.health` is published. The listening task holds the orchestrator through a `Weak`, so it never keeps it alive (Rust Book, ch. 15.6). The phrase list was chosen in JAR-47.
10. **Commands** (`try_handle`): `turn.submit`, `turn.interrupt` (`unknown_turn` for a turn this session never had), `speech.stop`, `voice.output`, `profile.list`, `profile.select`. Any other command is given back in `Err`, as `Arc::try_unwrap` gives its value back, for the service that owns it.
11. **Module layout**: `orchestrator.rs` (API and turn switching), `orchestrator/config.rs` (`OrchestratorConfig`), `orchestrator/ports.rs` (`Profiles`), `orchestrator/state.rs` (the session, behind a `std` mutex never held across an `.await`), `orchestrator/turn.rs` (relaying one turn), `orchestrator/speech.rs` (text for the voice), `orchestrator/utterance.rs` (what an utterance means), `orchestrator/commands.rs` and `orchestrator/voice.rs` (`impl Orchestrator` blocks, one per input). No child module imports its parent, except those `impl` blocks of its type.

## Consequences

- JAR-43 implements `Profiles` and publishes `profile.changed` and its notice on the bus; JAR-17 (HUD bridge) and JAR-11 (CLI) subscribe to the bus and pass commands to `try_handle`; the application calls `listen` once.
- `firstWordMs` in `turn.ended` is empty when the voice starts after the text has ended; the session's turn has it.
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

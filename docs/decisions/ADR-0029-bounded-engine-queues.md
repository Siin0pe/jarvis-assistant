# ADR-0029: Bounded engine queues, the voice events excepted

- Status: Accepted
- Date: 2026-12-06
- Tickets: JAR-122 (found in its review)

## Context

[ADR-0027](ADR-0027-bounded-event-bus.md) bounded the event bus, and AGENTS.md says to bound every queue a client fills by not reading. Three queues of the core were still unbounded:

- the agent loop sent a turn's events (text deltas, tool use, results) to the orchestrator on `mpsc::unbounded_channel`: a reader that stops reading, busy or stuck, lets the loop pull the model's whole answer into memory;
- the `Engine::take_notices` port returned an unbounded receiver for plugin notices, though a plugin is another process that may send without end;
- the `VoiceLink::take_events` port returned an unbounded receiver, on purpose: « so no `voice.final` or `voice.bargein` is ever dropped ».

Tokio's tutorial (« Backpressure and bounded channels ») states the practice: « Unbounded queues will eventually fill up all available memory »; when queuing is introduced, bound it. Guides on Tokio channels agree: bounded by default; unbounded only when the producer is known to be slower than the consumer.

## Decision

1. **The agent loop's events go through a channel of 32** (`ENGINE_EVENTS_KEPT`, the capacity of Tokio's tutorial for a channel between two tasks; at about 30 text deltas a second, about one second of answer). When it is full, the loop waits (backpressure), and the model's stream waits with it. Each send is raced with the turn's cancel token (`Sender::send` is cancel safe): a cancel stops the model's request within the 200 ms of §6.2 even when nobody reads. The final `Done` is awaited, not raced: the orchestrator reads a turn until `Done`, or drops the stream, which ends the send.
2. **Plugin notices come through a bounded receiver** (`take_notices` returns `mpsc::Receiver`): the plugin host (JAR-7) sends with `try_send` and drops a notice past its queue, logged. The mock keeps 64 (`MOCK_NOTICES_KEPT`); the host's capacity is set with JAR-7.
3. **Voice events stay unbounded, as a stated exception.** The voice chain is the producer: a few events per sentence, at the pace of speech, read at once by the core's listener. Making it wait would hold up the microphone's processing, and dropping one would lose a `voice.bargein` (the « stop ») or a `voice.final` (the request). This is the case the guidance allows: a producer slower than its consumer. The port's documentation says so.

## Consequences

- A turn's memory no longer depends on its reader: at most 32 events wait.
- `emit` in the agent loop is async and takes the cancel token.
- A plugin implementation of the notice port must choose a capacity and a drop policy (JAR-7).

## Sources

- [Tokio tutorial, Channels: « Backpressure and bounded channels »](https://tokio.rs/tokio/tutorial/channels): unbounded queues fill memory; `mpsc::channel(32)`.
- [tokio `mpsc::Sender::send`](https://docs.rs/tokio/latest/tokio/sync/mpsc/struct.Sender.html#method.send): waits for capacity; cancel safe.
- [ADR-0027](ADR-0027-bounded-event-bus.md).

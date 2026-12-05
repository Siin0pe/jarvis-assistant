# ADR-0027: A bounded event bus on `tokio::sync::broadcast`

- Status: Accepted
- Date: 2026-12-05
- Tickets: JAR-8 (found in its review)
- Supersedes: in [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), the unbounded channel per subscriber (point 1) and its consequence « a stalled subscriber makes its own channel grow »

## Context

ADR-0016 gave each subscriber of the `EventBus` its own unbounded channel, so that no event was ever lost, and set `tokio::sync::broadcast` aside because a slow receiver loses the oldest values and the HUD would miss parts of an answer. The price was written in its consequences: a subscriber that stops reading makes its channel grow without limit. The HUD bridge (JAR-17) and the CLI (JAR-11) are not built yet, so nothing subscribes in production; a frozen webview or a CLI left connected without reading would make Jarvis's memory grow until it stops.

The specification gives no buffer size. Published practice for an event stream to local or network clients bounds each subscriber's queue and acts when it is full: the NATS server disconnects a slow consumer, the Rust WebSocket server `sockudo` disconnects a client whose buffer is full by default, and NATS's .NET client gives each subscription a bounded channel of 1,024 messages by default. The user chose to follow that practice: a bounded queue, and a subscriber that falls behind is told, never left with a silent gap.

## Decision

1. **`EventBus` publishes on one `tokio::sync::broadcast` channel of 1,024 events** (`EVENTS_KEPT`, decided by the user on 2026-12-05 from NATS's .NET default). An event is stored once, whatever the number of subscribers, and the memory of the bus is bounded by that size.
2. **A subscriber 1,024 events behind gets `Lagged(n)`**, the number of events it missed, then goes on from the oldest event kept. It never misses an event silently: it treats `Lagged` as a reconnection and asks for the state again (`core.status`, and the session for a turn in progress). At about 30 events a second while the model answers, that takes more than 30 s without reading: a frozen subscriber, not a slow one.
3. **Numbering stays under one short lock**: `seq` is given and the event sent in one step, so `seq` order is delivery order (ADR-0016). Sending never waits.

## Consequences

- The memory of the bus no longer depends on its subscribers.
- JAR-17 (HUD bridge) and JAR-11 (CLI) handle `Lagged` as a reconnection: reload the state, then go on.
- `EventBus::subscribe` returns a `broadcast::Receiver`; `recv` gives a `Result`, closed when the bus is dropped.

## Sources

- [tokio `sync::broadcast`](https://docs.rs/tokio/latest/tokio/sync/broadcast/index.html): one ring buffer, `Lagged(n)` for a receiver that fell behind.
- [NATS, Slow Consumers](https://docs.nats.io/learn/resilient-clients/slow-consumers): the server disconnects a slow consumer.
- [NATS .NET client, slow consumers](https://nats-io.github.io/nats.net/documentation/advanced/slow-consumers.html): bounded channel of 1,024 messages per subscription by default.
- [sockudo 3.0.0 source](https://docs.rs/crate/sockudo/3.0.0/source/src/websocket.rs): `disconnect_on_full`.
- [ADR-0016](ADR-0016-orchestrator-and-event-bus.md).

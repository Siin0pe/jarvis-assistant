# ADR-0045: The HUD receives the core's events over a Tauri channel, acknowledged, with a snapshot after a lag

- Status: Proposed
- Date: 2026-12-07
- Ticket: JAR-137 (parent JAR-17)

## Context

The HUD's store (JAR-133) applies the core's `EventEnvelope`s; its commands reach the core through one Tauri command, `command` (JAR-138). The events had no way to the webview. The bus keeps 1,024 events for a subscriber that falls behind, then tells it `Lagged(n)` ([ADR-0027](ADR-0027-bounded-event-bus.md)); the HUD must not show a state with a silent gap, and a HUD that stops reading must not make Jarvis's memory grow (AGENTS.md, « Bound every queue a client fills by not reading »).

Tauri 2 offers two ways from Rust to the webview. Its guide says the event system « is not designed for low latency or high throughput situations », and that channels are « designed to be fast and deliver ordered data », used inside Tauri for a download's progress, a child process's output and WebSocket messages ([Calling the Frontend from Rust](https://v2.tauri.app/develop/calling-frontend/#channels)). A channel's `send` never waits for the page: on its own, it would queue every event in the webview whatever the page reads.

## Decision

1. **A channel per window.** The HUD opens it with the Tauri command `subscribe`; the shell's `Feeds` (`src-tauri/src/feed.rs`) keeps one feed per window label, a task with a cancel guard: the task stops when its window is destroyed, when the page subscribes again (a reload replaces the feed), when the channel is gone, or when Jarvis exits.
2. **One message in flight.** The HUD calls `feed_ack` once it applied a message; the next message waits for it. The events meanwhile stay in the bus's bounded buffer, so a HUD that stops reading costs at most what the bus keeps. Events are sent in batches of what is waiting, at most `EVENTS_KEPT`.
3. **A snapshot first, and after every lag** (`Feed::Snapshot`): the open conversation and the bus's `seq` read together under the session's lock (`Orchestrator::session_at`), then `status`. The orchestrator appends a `turn.delta` to the session and publishes it under that same lock, so the conversation holds exactly the deltas numbered up to the `seq`: the store skips the events up to it, as it skips repeats, and no text shows twice or goes missing. `status` is read after: an event past the `seq` it already holds sets again what it carries. `status` now carries `speaking` too, which the bus keeps from `speech.state`. On `Lagged(n)` the feed drops what it still holds, subscribes again and sends a new snapshot with `missed = n` (plus the events of a batch it dropped). A snapshot never fails: both reads are in memory.
4. **Three Tauri commands**, each declared in the app manifest and granted by name: `command`, `subscribe`, `feed_ack`. A command to the core stays a protocol `Command` through `command`; the feed's two commands carry a Tauri channel and a window's acknowledgment, which no protocol command can.

## Consequences

- A HUD frozen for long, or hidden and throttled, loses nothing silently: it shows the core's state again, and `HudState.lostEvents` and `reloaded` say how much it missed.
- On a snapshot with lost events (`missed > 0`), open popups close as on `popup.closed` and `plugins`, `connections` and `modelsFolder` are cleared, while open screens follow `HudState.reloaded` to read their lists again (`plugin.list`, `connection.list`, `modelsFolder.check`); what `status` does not carry and no screen reads back (sound levels, telemetry, the view asked) keeps its last value until its next event.
- `PROTOCOL_VERSION` goes to 11 (`Feed`, `CoreStatus.speaking`).
- A snapshot's turn times are the snapshot's own on the bus clock: the history times turns on the wall clock.
- The bus's lock is taken under the session's while a delta is published; nothing takes them the other way round (the bus calls nobody under its lock).
- Each batch costs one IPC call back (`feed_ack`); at the core's 30 events a second, that is at most 30 calls a second.

## Sources

- Tauri 2, [Calling the Frontend from Rust: Channels](https://v2.tauri.app/develop/calling-frontend/#channels) and [Event System](https://v2.tauri.app/develop/calling-frontend/#event-system).
- Tokio, [`broadcast` receiver lagging](https://docs.rs/tokio/latest/tokio/sync/broadcast/index.html#lagging) and [`Notify::notify_one`](https://docs.rs/tokio/latest/tokio/sync/struct.Notify.html#method.notify_one) (one permit stored at most).

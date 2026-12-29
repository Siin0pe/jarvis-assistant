# ADR-0194: The stepped clock watches the speech queue's channels

- Status: Proposed
- Date: 2026-12-29
- Ticket: JAR-129
- Extends: [ADR-0068](ADR-0068-stepped-clock.md)

## Context

`SteppedClock::advance` moves time only once every worker it woke sleeps on
the clock again or finishes. The `Speaker`'s synthesis and playback threads
also block on channels: the clock takes them for working threads and the
step fails. The speech measure's tests stayed on real time for this reason.

## Decision

- The `Clock` port gains `register_queue` and `queue_event`, which do nothing
  by default. `SteppedClock` alone implements them.
- The `Speaker` keeps its `std` channels, wrapped (`channel.rs`) to tell
  the clock when a thread enters and leaves a blocking send or receive, and
  how many messages are offered and not yet taken.
- A worker blocked in a receive with a message offered, or in a send with
  room left, counts as working: time cannot move between a send and the
  wake-up of its receiver.
- `wait_for_workers` counts finished workers too: a short measure can end a
  thread before the test waits for it.

## Rejected

- **Channel waits as clock sleeps** (`try_recv`, then a sleep that `wake`
  ends): it changes how the application's threads wait, and `wake` would cut
  every other sleep on the system clock short, the fake voice's cost included.
- **A `Speaker` driven step by step**, without its threads: the test would no
  longer run the queue the application runs.

## Not covered

- A closed channel is not watched: a receiver that wakes because every sender
  is gone only ends.
- Two threads due at the same instant wake in the order they registered, and
  the `Speaker`'s two threads register in either order. The measures do not
  depend on it.

## Consequences

The application's clock watches no channel: its threads block as before. A
new channel between workers of a stepped test goes through `channel.rs`.

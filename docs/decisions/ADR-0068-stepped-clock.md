# ADR-0068: A `Clock` port for the voice and its benches, stepped by the test

- Status: Accepted (2026-12-09, accepted by the human)
- Date: 2026-12-09
- Ticket: JAR-129
- Research: [docs/research/clock.md](../research/clock.md)

## Context

`jarvis-voice` and `jarvis-bench` read real time (`Instant::now`, `thread::sleep`, `recv_timeout`) on real threads, so a test's result depends on the machine's load. A loaded macOS runner failed two tests in 80 CI runs; #101 and #102 moved their bounds, but no real-time bound is safe, and nextest is set to fail on the first unstable test. The core does not have the problem: it runs on tokio, with `ManualClock` and tokio's paused clock.

A clock that only freezes a number is not enough here. The voice runs on several real threads (synthesis, playback, the paced device), and the OS picks the order of their wake-ups. To make a result exact, the clock must step them: advance, wake the sleepers that are due, and wait until each has slept again or finished.

No crate does this (`mock_instant`, `fake_instant`, `clock`, `quanta` only move a value; `tokio::time::pause` does not reach std threads; `loom` and `shuttle` test permutations, not time). Details and sources: the research page.

## Decision

- **A `Clock` port**, with `now()` (time since the clock started), `sleep_until(deadline)` and `sleep(duration)`. Two implementations: `SystemClock`, the application's, and `SteppedClock`, advanced by the test.
- **Production changes by one parameter, not by behaviour.** The voice's output ring, the listening loop and the levels take a `Clock` where they read time; the `Speaker` passes it on; the composition root passes `SystemClock`. `tts/engine.rs`'s `Instant::now()` measures a load's duration for a log, not a wait: it stays real.
- **`SteppedClock` steps threads, it does not only set a value.**
  - Every thread that sleeps on it holds a `WorkerGuard` for its whole life; dropping the guard says the thread is done. `sleep_until` refuses a thread without a guard, so a test cannot fall back to real time by mistake.
  - `advance(step)` moves time to the next due deadline (at most the step's target), wakes that one worker, and waits until it sleeps again or finishes; it repeats until no deadline is left in the step, then sets the clock to the target.
  - Two workers due at the same instant wake in the order their guards were taken: a run repeats exactly.
- **A hang fails with a message, not at nextest's 30 s.** A worker woken by a step that neither sleeps again nor finishes within the hang timeout (5 s) fails the step with the worker's id, the clock's position and a hint (the test did not advance the clock, or a thread waits for something no step provides). A test that drives the clock in a loop also carries a virtual deadline.
- **Tests that check real time stay real.** The 100 ms stop budget (`speaker_stop.rs`, `speaker.rs`), the paced device's real rendering and the real-model benches are marked as real-time tests and run in a job that does not block the merge, or as a measure on the reference machine. A `Clock` does not make them reliable.
- **Stages.** Stage 1 (JAR-129, this proposal) designs the port and proves it on one bench test (`tts/playback.rs`), with no change to `jarvis-voice`. Stage 2 moves the port into `jarvis-voice` and converts the other calls, once the voice is stable and its owner has read this.

## Not decided here

- **Waits that a command cuts short.** `listening.rs` blocks in `recv_timeout(READ_EVERY)`, and a command ends the wait early. A stepped clock only wakes on time, so stage 2 replaces it with `try_recv` then a clock sleep, and gives the clock a `wake` that makes a sleeper re-check a condition without moving time.
- **Where the port lives.** In `jarvis-bench` for the prototype; in `jarvis-voice` for stage 2 (a port belongs to the crate that needs it, and the bench depends on the voice, not the reverse).
- **How the real-time job is run** (a separate CI job, or only on the reference machine).

## Consequences

- Tests of logic stop depending on the load, and a hanging test fails in seconds with a message that says which thread waits.
- A test on simulated time can pass while the real system has a timing problem (a sound card's latency, a thread the OS paused, as #102 showed); the real-time tests that remain are what covers that.
- A stepped test must be written against the clock: a thread that waits for something no step provides hangs until the hang timeout.
- About 80 calls in the bench and about ten in `jarvis-voice` to move in stage 2; the voice's constructors get one more parameter.
- This ADR changes nothing in production until stage 2.

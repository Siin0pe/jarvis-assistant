# A manual clock for the voice and its benches

JAR-129, checked on 2026-12-09. Stage 1: what exists, what a manual clock
must do here, and the prototype that proves it. The decision is an ADR
proposal (number 0068, Proposed), drafted with this change; it does not
live in `docs/decisions/` yet.

## What the tests need

`jarvis-voice` and `jarvis-bench` read real time (`Instant::now`,
`thread::sleep`, `recv_timeout`) on real threads. A loaded macOS runner
failed two tests in 80 CI runs; #101 and #102 moved their bounds, but no
real-time bound is safe, and `flaky-result = "fail"` is meant to fail on
the first unstable test. The core does not have this problem: it is
asynchronous on tokio, with `ManualClock` and tokio's paused clock.

A manual clock for the voice must do more than freeze a value. The voice
runs on several real threads (synthesis, playback, the paced device), and
the OS picks the order of their wake-ups. To make a result exact, the
clock must step them: advance by a duration, wake the sleepers that are
due, and wait until each has slept again or finished before moving on.

## Candidates

| Crate | Latest | Last release | License | `rust-version` | Verdict |
|---|---|---|---|---|---|
| [`mock_instant`](https://crates.io/crates/mock_instant) | 0.6.1 | 2026-06-08 | 0BSD | none declared | Value only: `MockClock::advance` moves a number; no sleep, no thread wait. |
| [`fake_instant`](https://crates.io/crates/fake_instant) | 0.5.0 | 2023-04-29 | MIT OR BSD-3-Clause | none declared | Value only, and unmaintained: last release three years ago. |
| [`clock`](https://crates.io/crates/clock) | 0.5.0 | 2026-11-01 | MIT | 1.86.0 | A `Clock` enum with a `FakeClock` (`advance`, `unwind`); reads time, does not sleep or step. |
| [`quanta`](https://crates.io/crates/quanta) | 0.13.0 | 2026-09-27 | MIT | 1.87 | A high-speed timing library with a `Mock` (`increment`, `decrement`); no sleep; default features include `flaky_tests`. Overkill. |
| [`tokio`](https://docs.rs/tokio/1/tokio/time/fn.pause.html) | 1.54.1 | 2026-10-21 | MIT | — | `time::pause`/`advance` only moves tokio's own timers; the voice uses std threads and std `Instant`. Not applicable. |
| [`loom`](https://crates.io/crates/loom) | 0.7.3 | 2026-11-08 | MIT | — | Permutation testing of concurrency, not a clock: it replaces the synchronization and never drives a `std::thread::sleep`. |
| [`shuttle`](https://crates.io/crates/shuttle) | 0.9.11 | 2026-12-02 | Apache-2.0 | — | Randomised concurrency testing, same reason as `loom`. |
| [`ntest`](https://crates.io/crates/ntest) | 0.10.0 | 2026-09-28 | MIT | — | `#[timeout]` bounds a hanging test; it does not make one deterministic, and nextest already bounds it at 30 s. |

`cargo deny` accepts every license above (`0BSD`, `MIT`, `BSD-3-Clause`
are in `deny.toml`'s `allow`), and `clock` 0.5 and `quanta` 0.13 declare a
`rust-version` below the workspace's 1.92. The versions are from crates.io's
API and each crate's docs.rs page, read on 2026-12-09.

`mock_instant` is the closest: its `global` mode shares one clock across
threads, and its README recommends it for multi-threaded tests. But
`MockClock::advance` only moves the number; a thread blocked in
`thread::sleep` still sleeps for real, and nothing orders two threads that
wake at the same instant. The same holds for `fake_instant`, the `clock`
crate's `FakeClock` and `quanta`'s `Mock`.

## What was built, and why not a crate

`SteppedClock` (in `jarvis-bench` for this stage, on `parking_lot`, which
the workspace already depends on) adds the missing half:

- Every thread that sleeps on it holds a `WorkerGuard` for its whole life.
  Dropping the guard says the thread is done.
- `sleep_until(deadline)` registers the deadline and blocks; it refuses a
  thread without a guard, so a test cannot silently fall back to real time.
- `advance(step)` moves time to the next deadline that is due, at most the
  step's target, wakes that one worker, and waits until it sleeps again or
  finishes; it repeats until the step has no deadline left, then sets the
  clock to the target. Two workers due at the same instant wake in the
  order their guards were taken, so a run repeats exactly.
- A worker woken by a step that neither sleeps again nor finishes within
  the hang timeout (5 s, below nextest's 30 s) fails the step with the
  worker's id, the clock's position and a hint: the test did not advance
  the clock, or a thread waits for something no step provides. A test that
  drives the clock in a loop also carries a virtual deadline, so it fails
  in virtual time rather than at nextest's limit.

The prototype moves one bench output (`tts/playback.rs`'s `RealTime`) onto
the clock and adds one test to it: a 0.5 s playback on a worker thread,
the test advancing 10 ms at a time. The test asserts the playback's exact
end (`0.500 s`) and the log's `(started, ended)` pair, with no real sleep.
On the system clock the test would take about half a second of wall time,
and a loaded machine would move its result; on the stepped clock it is 50
condition-variable round trips, and the result is the same at any load.

## What remains for stage 2

The other ~80 calls: `chain/device.rs` (`PacedDevice`), `chain/stop.rs`,
`chain/listen.rs`, `chain/microphone.rs`, `tts/measure.rs`, `tts/fake.rs`,
`tts/playback.rs` in the bench; `tts/output/ring.rs`,
`service/listening.rs` and `levels.rs` in `jarvis-voice`. The port has to
move into `jarvis-voice`, and the composition root and the bench pass a
`SystemClock`. `tts/engine.rs`'s `Instant::now()` is the load's duration
in a log, not a wait: it stays real.

One wait does not fit a clock as it stands: `listening.rs` blocks in
`recv_timeout(READ_EVERY)` and a command cuts the wait short. A stepped
clock can only wake on time, so stage 2 replaces it with `try_recv` then a
clock sleep, and gives the clock a way to re-check a condition when a
command arrives (a `wake` that shortens the current sleep without moving
time). The ADR proposal records this as an open point.

Tests that check real-time behaviour stay real and move to a separate
job: the 100 ms stop budget (`speaker_stop.rs`, `speaker.rs`), the paced
device's real rendering, and the real-model benches. They are run on the
reference machine or in a job that does not block the merge, as the ADR
proposal describes.

## References

- [mock_instant README](https://github.com/museun/mock_instant) (global vs
  thread-local, `MockClock::advance`)
- [fake_instant README](https://github.com/MingweiSamuel/fake_instant)
- [`clock` crate docs](https://docs.rs/clock/0.5.0/clock/) (`Clock`,
  `FakeClock`)
- [`quanta::Mock` docs](https://docs.rs/quanta/0.13.0/quanta/struct.Mock.html)
- [tokio `time::pause`](https://docs.rs/tokio/1/tokio/time/fn.pause.html)
  and [`time::advance`](https://docs.rs/tokio/1/tokio/time/fn.advance.html)
- [tokio-rs/loom](https://crates.io/crates/loom),
  [awslabs/shuttle](https://crates.io/crates/shuttle)
- [ntest](https://crates.io/crates/ntest)

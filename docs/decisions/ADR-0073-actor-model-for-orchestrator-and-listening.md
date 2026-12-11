# ADR-0073: An actor model for the orchestrator and the listening controller: keep the locks, fix the wait behind `running`

- Status: **Proposed** (the human decides; nothing here is accepted). It does not supersede [ADR-0016](ADR-0016-orchestrator-and-event-bus.md): if the human chooses adoption, a later ADR supersedes the points of 0016 it changes.
- Date: 2026-12-10
- Tickets: JAR-294 (this ADR); applied by JAR-276

## Context

An outside review of the architecture (2026-12-10) proposed replacing the internal locks of `Orchestrator` and `ListenController` by one actor task each, owning its state and fed by a `tokio::sync::mpsc` channel, and called it « without risk of deadlock ». The review read neither the specification nor the ADRs. This ADR decides on evidence: the code read ([the survey](../research/jar-294-locks-and-actor-model.md)), the sources, a prototype and measures. The prototype is `ListenActor` on the branch [`proto/jar-294`](https://github.com/Siin0pe/jarvis-assistant/tree/proto/jar-294) (commit `83863e3`), never merged into `main`.

The requirements the answer must hold: an interruption or « stop » within 200 ms (spec §6.2), the voice cut within 100 ms (§6.1), bounded queues with a stated behaviour when full ([ADR-0027](ADR-0027-bounded-event-bus.md), [ADR-0029](ADR-0029-bounded-engine-queues.md)), no lock held across a wait someone may cancel (AGENTS.md), and the `turn_id` in every log line (ENF-10).

## What was found

### The review's premise, checked

- The four locks it named exist (`shared`, `running`, `hush`, `ptt`); the survey lists seven in the orchestrator and four in the controller.
- « No deadlock » is false in general, by the source the review's own pattern comes from: Ryhl's *Actors with Tokio*, « Beware of cycles »: « a cycle can also result in a deadlock where each actor in the cycle is waiting for the next actor to receive a message. To avoid such a deadlock, you must make sure that there are no cycles of channels with bounded capacity ». Today's locks have no cycle either, as far as the survey could read: `running` → listening `order`, `ptt` → `order`, `history_change` → `running`, and the controller never calls the orchestrator.

### Measures (this machine: 4 cores, other agents running, load average 5 to 13; mock model and mock voice; two runs where two values are given)

| What | Result |
|---|---|
| **M1** `interrupt()` of a turn mid-answer, **at rest**, 40 samples | returns in p50 0.4 to 1.3 ms, p95 0.5 to 6.9 ms, max 13.5 ms; `turn.ended` follows within 0.02 ms of the return |
| **M1** the same, **under load** (2 spinning threads) | p50 0.3 to 0.4 ms, p95 0.6 to 3.9 ms, max 8.9 ms |
| **M2** `interrupt()` while `between_turns` holds `running` for an install of 50 / 300 / 1,000 ms | waits 25 / 281 / 976 ms; `stop_speech()` (the `hush` token) takes 12 µs in all three |
| **M3a** cost of one controller input, one caller, 1,000 × 3 inputs | locks 0.79 ms, actor 0.84 ms (equal within the noise; both dominated by what they share, under load ≈ 10) |
| **M3b** `stop()` queued behind a pause and 20 inputs, voice call of 200 ms | locks 396 ms, actor 395 ms |
| **M3b** the same with a voice call of 50 ms (one run each) | locks 51 ms, actor 97 ms (not explained; not conclusive) |
| **M3c** voice stuck, 200 `on_speech_start()` | locks: all returned in 32 to 53 µs, none dropped, `state()` readable; actor: 64 queued, **136 dropped** |
| **M3c** voice stuck, `on_activity().await` on the actor | 3 of 3 still waiting after 100 ms: a full queue makes the sender wait |

What they say, and do not say:

1. **The lock design is not slow.** The interruption's own cost is about a millisecond, far below 200 ms; the 200 ms is the engine's bound, not the lock's. The actor has no measured gain: M3a and M3b are equal where they are conclusive. They were measured with mocks: nothing here measures the real engine, the real voice or a real model's end of turn.
2. **The one real delay is a lock, not a lock design: `between_turns` holds `running` for the whole install** (`orchestrator/between.rs`), so an interruption of any turn, a barge-in or a « stop » that goes through `running` waits for it (M2). It exceeds 200 ms once the install exceeds about 220 ms; the install's real duration was **not measured**. An actor would not remove this: a slow command delays the messages behind it (one task, one message at a time; the article says to keep an actor's I/O simple). The cure is the same in both designs: the install must not hold what an interruption takes.
3. **The actor moves risks rather than removing them.** From the prototype:
   - *Reads.* `state()` and `hears_requests()` become a snapshot the actor publishes. `hears_final()` consumes a flag, so it became an `async` request with a reply; `close_window()` became `async`. The callers in `orchestrator/voice.rs` and `direct.rs` change.
   - *Read your own write.* A first version where inputs only queued a message failed 10 of 27 timer tests, because the next read did not see the input. Each input now waits for an acknowledgement: the caller waits for the actor, as it waited for `order`.
   - *Bounded queue.* The 64-message queue makes a sender wait when full (M3c); a synchronous input that must never wait (`on_speech_start`) can only `try_send` and **drops** (136 of 200 with a stuck voice). With locks, the same input never waits and never drops. ADR-0029 accepts one stated exception, the voice events (unbounded); a dropping input would be another.
   - *Cancel safety.* The controller's `apply` is cancel safe by not recording until the voice has the state (its comment). A queued actor message is applied even if the caller gave up. Not tested; it follows from `send` having completed.
   - *`turn_id` in logs (ENF-10).* An actor lives across turns, so a turn's span does not enter it; a message would have to carry the id or the span. The controller's logs carry none today (its timers use `tokio::spawn` without the span).
4. **What the actor does give.** Four mutexes of the controller become fields of one task; a timer's expiry is a branch of the `select!` loop, so its serialization with every rearm (JAR-224, the rule of AGENTS.md) holds by construction instead of by discipline: the 28 ported tests pass, including the JAR-224 race test with unchanged assertions once the caller waits for the acknowledgement. This removes a class of mistake the repository has already paid for (JAR-224).

## Options

1. **Keep the locks** and fix the wait behind `running` (below).
2. **Adopt in part**: the `ListenController` only, as `ListenActor`; the orchestrator keeps its locks.
3. **Adopt** for both.

## Recommendation (for the human)

**Option 1.** The measures show no latency gain, the requirements are met by a margin of about two orders of magnitude, and the actor costs: three public signatures, a snapshot with a visible lag, a synchronous input that drops when the queue is full (ADR-0029 accepts an unbounded queue only for the voice events, as a stated exception), and a change in what a dropped caller means. The gain it does bring (timer serialization by construction) is real but local to the controller (option 2) and is not urgent: the rule exists, the tests (`listen_pause_race.rs`) pin it. If the controller's timers grow, option 2 is ready on `proto/jar-294`.

The fix to make in any option, which the review did not see: **an interruption must not wait for an install.** Two designs to choose between, neither prototyped: (a) `between_turns` takes `running` only to claim « no turn runs » and marks the orchestrator as installing, and a new request or an interruption during it is refused or queued with a spoken notice rather than waiting; (b) the interruption cancels the running turn's token held outside `running` (a `CancellationToken` behind a `std` mutex read without `running`, as `hush` already is), so the lock is needed only to replace the turn. The cheapest, (b), is a small change to `interrupt_held` and `interrupt`; (a) changes what the user sees during an install.

## What JAR-276 applies

- **Option 1:** the orchestrator's refactor keeps `shared`, `running`, `hush`, `ptt`, `history_change`, `settings_write`, `pending_profile` as they are and splits files only. The `between_turns` fix is a separate change decided with this ADR; JAR-276 does not make it silently.
- **Option 2 or 3:** a new ADR supersedes the points of ADR-0016 it changes (point 2, « the async mutex around the running turn is held across that wait on purpose »), and JAR-276 applies it after the human accepts.

## Consequences (of the recommendation)

- No production code changes with this ADR. `proto/jar-294` stays as a reference and is not merged.
- The survey's « order between locks » becomes a reference for the next change to `Orchestrator`.
- M2 is a number to confirm: the install's duration, and whether a « stop » while installing can happen (the update runs between turns), were not established.

## Sources

- Project specification §6.1, §6.2, ENF-10; [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), [ADR-0018](ADR-0018-profile-manager.md), [ADR-0027](ADR-0027-bounded-event-bus.md), [ADR-0029](ADR-0029-bounded-engine-queues.md); AGENTS.md rules cited above.
- Alice Ryhl, [Actors with Tokio](https://ryhl.io/blog/actors-with-tokio/) (2021-02-13): « The Recipe », « No responses to messages », « Beware of cycles », « Shutdown of actor ».
- [tokio `sync::mpsc`](https://docs.rs/tokio/latest/tokio/sync/mpsc/index.html): bounded channels and backpressure; [`CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html).
- The code read: `crates/jarvis-core/src/orchestrator.rs`, `orchestrator/{between,sessions,turn,voice,voices,state,assistant_settings,settings}.rs`, `listen.rs`, `listen/{timers,schedule,transition}.rs`, at `main` `c1ab288`.
- The prototype and its measures: branch `proto/jar-294`, `crates/jarvis-core/src/listen_actor.rs`, `tests/listen_actor_*.rs`, `tests/jar294_measures.rs`.

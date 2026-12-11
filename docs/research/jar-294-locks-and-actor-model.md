# JAR-294 · The locks of the orchestrator and the listening controller, and the actor model

Read on `main` at `c1ab288` (2026-12-10), for [ADR-0073](../decisions/ADR-0073-actor-model-for-orchestrator-and-listening.md). Nothing here was taken from the outside review without a check: it named `shared`, `running`, `hush` and `ptt`; all four exist, and the others below were found by reading `grep` for `Mutex` over `orchestrator.rs`, `orchestrator/` and `listen/`. The prototype and the measures are on the branch [`proto/jar-294`](https://github.com/Siin0pe/jarvis-assistant/tree/proto/jar-294), never merged.

## 1. The locks, as read

### The orchestrator (`crates/jarvis-core/src/orchestrator.rs`, fields at lines 77-100)

| Lock | Kind | What it protects | Who takes it, and how long |
|---|---|---|---|
| `shared` | `parking_lot::Mutex<Shared>` | the session, the settings the turns read, the model's health, the first word, the telemetry measures (`orchestrator/state.rs`) | the turn's relay on every delta (the text is appended and published under one hold, so `session_at` sees both or neither, `turn.rs`), the turn's end (first word and end under one hold, `turn.rs`), voice events (`TtsStarted`, `voice.rs`), the commands that read a setting, the session commands. Microseconds, never across an `.await` (ADR-0018). |
| `running` | `tokio::sync::Mutex<Option<Running>>` | the handle of the running turn (id, cancel guard, task) | `start_with`, held from before the previous turn is stopped to the new turn's spawn: the wait inside is the end of the interrupted turn, bounded by the engine's 200 ms, and `listen.on_turn_started().await` (which takes the listening `order`); `interrupt` and `interrupt_held` (barge-in, « stop », profile switch, `listen.stop`, `history.resume` and `history.delete`); `running_turn`; `test_voice` until the sentence is queued; `switch_after` until `profiles.select` has accepted the switch; **`between_turns`, held for the whole of `work`, which is the update's install** (`between.rs`). |
| `hush` | `parking_lot::Mutex<CancellationToken>` | the last turn's token that silences its spoken wait | `speech.stop` and each new turn. A `std` mutex on purpose: its comment says `speech.stop` must not wait for `running`. Nanoseconds. |
| `settings_write` | `tokio::sync::Mutex<()>` | one record of the settings or the theme at a time | `record_settings`, `theme`: held across the store's write. |
| `ptt` | `tokio::sync::Mutex<()>` | the order of a push-to-talk press and release | `voice.ptt`, from the press or release to its last voice call, including `listen.wake`, so it takes the listening `order` while holding `ptt`. |
| `pending_profile` | `parking_lot::Mutex<PendingSwitch>` | the profile the model last asked for | `switch_after` and `assistant_settings`: plain data, microseconds. |
| `history_change` | `tokio::sync::Mutex<()>` | a check and its change in `history.resume` and `history.delete` | those two commands only; turns never take it. It is held while they call `interrupt_held`, which takes `running`. |

Not locks: `records` (a `TaskTracker`) and `shortcut_keys` (a `OnceLock`).

### The listening controller (`crates/jarvis-core/src/listen.rs`, fields at lines 64-78)

| Lock | Kind | What it protects | Who takes it, and how long |
|---|---|---|---|
| `order` | `tokio::sync::Mutex<()>` | the order of the inputs that change the state or arm a timer (JAR-224) | every input except the reads; held **across `voice.set_listen_state(..).await`**, which the comment calls a short call (it sets a flag of the listening thread). The automatic pause takes it from its check to the pause's effect. |
| `state` | `parking_lot::Mutex<ListenState>` | the state, read without waiting by `state()` | recorded only once the voice has the new state; microseconds. |
| `timers` | `parking_lot::Mutex<Timers>` | the window, the automatic pause, the utterance and turn/speech flags | never held with `state`, nor across a wait. Expiry checks the timer's token under it. |
| `timeouts` | `parking_lot::Mutex<ListenTimeouts>` | the three durations `settings.update` changes | read while `timers` is held in `answered_in_order` (`timers` then `timeouts`); no path takes them the other way round. |

### The order between locks, as read

`running` then the listening `order` (`start_with` calls `on_turn_started`); `ptt` then `order`; `history_change` then `running`. The controller never calls the orchestrator, so no path takes them the other way. No cycle was found; this is a reading, not a proof.

One chain matters for the 200 ms: `stop` holds the turn out of `running`, then awaits the turn's task, and the task's last act in `end` is `self.listen.on_turn_ended().await`, which waits for `order`, which another input may hold across `voice.set_listen_state`. An interruption therefore depends on the voice's `set_listen_state` returning (read in `turn.rs` and `listen.rs`; the stuck-voice case is measured in the ADR, the chain itself is not).

## 2. The invariants they give today

- **Two turns never overlap** (ADR-0016, point 2): `running` is held while one turn replaces another; the wait inside is the interrupted turn's end, bounded by the engine (200 ms).
- **A turn's delta and the bus order agree** (JAR-137): appended and published under `shared`.
- **A snapshot is queued under the lock that changes the value** (AGENTS.md, « Hand a snapshot to a queue under the lock that changes the value »): `end` records under `shared`.
- **A timer's expiry is serialized with every rearm** (AGENTS.md, « Serialize a timer's expiry with every rearm that can replace it », JAR-224): every rearm takes `order`, as the pause does.
- **No lock is held for what it only had to start** (AGENTS.md, « Release a lock before waiting for what it only had to start », JAR-208): `switch_after` drops `running` before the new model loads.
- **`speech.stop` does not wait for a turn being replaced**: `hush` is its own `std` mutex.

## 3. The actor model, from its sources

Alice Ryhl, [Actors with Tokio](https://ryhl.io/blog/actors-with-tokio/) (2021-02-13), and the tokio documentation:

- An actor is « a self-contained task that performs some job independently of other parts of the program », in two parts: the task and the handle, which « is also what keeps the actor alive » (the article, « The Recipe »). A reply goes through a `oneshot` channel per message.
- Bounded channel: « You should still make sure to use a bounded channel so that the number of messages waiting in the channel don't grow without bound »; `send` « needs to wait for more space in the channel » (« No responses to messages »). tokio: with a bounded channel « trying to send another message will wait until a message is received », which « provides backpressure » ([`sync::mpsc`](https://docs.rs/tokio/latest/tokio/sync/mpsc/index.html)).
- **What it does not guarantee: no deadlock.** « a cycle can also result in a deadlock where each actor in the cycle is waiting for the next actor to receive a message. To avoid such a deadlock, you must make sure that there are no cycles of channels with bounded capacity » (« Beware of cycles »). A `oneshot` reply and `try_send` cannot be part of such a cycle, because they never wait.
- Shutdown: when every sender is dropped the actor can end (« Shutdown of actor »). Two actors that hold each other's handle never end (« Actors sending messages to other actors »).
- **A slow message delaying the next ones** is not stated as such in the article; it follows from one task taking one message at a time, and is measured below. The article only advises keeping the I/O of an actor simple.
- [`CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html): `cancel` wakes every waiting task; `cancelled()` is cancel safe and « completes immediately if the token is already cancelled »; a `DropGuard` cancels on drop. A token is a way to reach a task **outside its queue**.

The outside review's claim that the model is « without risk of deadlock » is therefore false in general, by the article's own « Beware of cycles ».

## 4. Prototype and measures

The prototype is `ListenActor` (`crates/jarvis-core/src/listen_actor.rs`, 300 lines) on the branch `proto/jar-294`, commit `83863e3`: one task, a bounded queue of 64 messages, the timers as branches of its `select!` loop, the same transitions and publication order. The 28 timer and race tests of `listen_timers.rs` and `listen_pause_race.rs` were copied (`listen_actor_*.rs`) with the three changes below, and all 28 pass. The measures are `tests/jar294_measures.rs`, run on this machine (4 cores, other agents running: load average 5 to 13 during the runs), mock voice and mock model, 40 samples per series, **two runs**; the numbers are in the ADR.

What the port had to change, and why it matters:

1. A first version where inputs only queued a message (fire and forget) failed 10 of the 27 timer tests: `on_answer_spoken().await` returned before the actor applied it, so the next read of `hears_requests()` did not see it. Every input now waits for an acknowledgement (a request-response, the article's `oneshot`).
2. `hears_final()` consumes a flag, so it became a request with a reply (`async`); `close_window()` became `async` for the same reason. `on_speech_start()` stays synchronous (`try_send`) and can drop its message when the queue is full.
3. The test of JAR-224 passes with the same assertions, once the caller waits for the acknowledgement.

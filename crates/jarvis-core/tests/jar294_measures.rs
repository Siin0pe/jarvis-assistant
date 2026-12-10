//! JAR-294 measures (prototype branch only): the interruption delay of the
//! lock design, and the controller as locks against the controller as an
//! actor. Run by hand, one test at a time:
//! `cargo test -p jarvis-core --test jar294_measures -- --ignored --nocapture --test-threads=1`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "a measure prints its numbers"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use fakes::{Answer, FakeTools, text};
use futures::FutureExt as _;
use jarvis_core::listen_actor::ListenActor;
use jarvis_core::{EventBus, ListenController, ListenTimeouts, Turns, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Event, Lang, ListenState, TurnId, VoiceError, VoiceEvent,
    VoiceLevels, VoiceLink, VoiceMode,
};
use support::{ask, next, setup, until_ended};
use tokio::sync::{mpsc, watch};

fn summary(name: &str, samples: &mut [Duration]) {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q) as usize];
    eprintln!(
        "{name}: n={} p50={:?} p95={:?} max={:?}",
        samples.len(),
        at(0.5),
        at(0.95),
        samples[samples.len() - 1]
    );
}

/// Spins `n` threads until dropped: the load of a busy machine.
struct Load(Arc<AtomicBool>);

impl Load {
    fn start(n: usize) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        for _ in 0..n {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut x = 1_u64;
                while !stop.load(Ordering::Relaxed) {
                    x = std::hint::black_box(
                        x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1),
                    );
                }
            });
        }
        Self(stop)
    }
}

impl Drop for Load {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// One interruption of a turn mid-answer: how long `interrupt` takes to
/// return, and how long until `turn.ended`.
async fn one_interruption() -> (Duration, Duration) {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    tokio::time::sleep(Duration::from_millis(20)).await;
    let asked = Instant::now();
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    let returned = asked.elapsed();
    until_ended(&mut s.events, &turn_id).await;
    (returned, asked.elapsed())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measure"]
async fn m1_interruption_at_rest_and_under_load() {
    for (label, load) in [("rest", 0), ("load: 2 spinning threads", 2)] {
        let _load = Load::start(load);
        let (mut returned, mut ended) = (Vec::new(), Vec::new());
        for _ in 0..40 {
            let (r, e) = one_interruption().await;
            returned.push(r);
            ended.push(e);
        }
        summary(&format!("M1 {label}, interrupt() returns"), &mut returned);
        summary(&format!("M1 {label}, until turn.ended"), &mut ended);
    }
}

/// `running` is held by an update install between two turns
/// (`between_turns`): the interruption of any turn waits for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measure"]
async fn m2_interruption_behind_an_install_between_turns() {
    for install_ms in [50_u64, 300, 1_000] {
        let s = setup(vec![], FakeTools::new(&[]), true);
        let orchestrator = Arc::clone(&s.orchestrator);
        let install = tokio::spawn(async move {
            orchestrator
                .between_turns(
                    async move { tokio::time::sleep(Duration::from_millis(install_ms)).await }
                        .boxed(),
                )
                .await
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        let asked = Instant::now();
        let _ = s.orchestrator.interrupt(&TurnId::new("none")).await;
        let waited = asked.elapsed();
        let speech = Instant::now();
        s.orchestrator.stop_speech().await;
        eprintln!(
            "M2 install {install_ms} ms: interrupt() waited {waited:?}; stop_speech() (the `hush` token) took {:?}",
            speech.elapsed()
        );
        install.await.unwrap();
    }
}

/// The voice of the controller tests, slowed or held.
struct SlowVoice {
    inner: MockVoiceLink,
    delay: Duration,
}

#[async_trait]
impl VoiceLink for SlowVoice {
    async fn speak(&self, t: String, id: TurnId, l: Lang) -> Result<(), VoiceError> {
        self.inner.speak(t, id, l).await
    }
    async fn end_turn(&self, id: TurnId) {
        self.inner.end_turn(id).await;
    }
    async fn stop(&self) {
        self.inner.stop().await;
    }
    async fn set_mode(&self, m: VoiceMode) -> Result<(), VoiceError> {
        self.inner.set_mode(m).await
    }
    async fn set_listen_state(&self, s: ListenState) {
        tokio::time::sleep(self.delay).await;
        self.inner.set_listen_state(s).await;
    }
    async fn push_to_talk(&self, p: bool) {
        self.inner.push_to_talk(p).await;
    }
    async fn configure(&self, s: &CoreSettings) -> Result<(), VoiceError> {
        self.inner.configure(s).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.inner.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.inner.voices().await
    }
    async fn report_levels(&self, e: bool) {
        self.inner.report_levels(e).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.inner.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.inner.take_events()
    }
}

fn slow(delay_ms: u64) -> Arc<SlowVoice> {
    Arc::new(SlowVoice {
        inner: MockVoiceLink::default(),
        delay: Duration::from_millis(delay_ms),
    })
}

/// The cost of one input, with a voice that answers at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measure"]
async fn m3a_cost_of_an_input() {
    const ROUNDS: u32 = 1_000;
    let locks = ListenController::new(slow(0), EventBus::new(), ListenTimeouts::default());
    let started = Instant::now();
    for _ in 0..ROUNDS {
        locks.wake(WakeSource::WakeWord).await;
        locks.on_activity().await;
        locks.pause().await;
    }
    let locks_time = started.elapsed() / (3 * ROUNDS);
    let actor = ListenActor::new(slow(0), EventBus::new(), ListenTimeouts::default());
    let started = Instant::now();
    for _ in 0..ROUNDS {
        actor.wake(WakeSource::WakeWord).await;
        actor.on_activity().await;
        actor.pause().await;
    }
    let actor_time = started.elapsed() / (3 * ROUNDS);
    eprintln!("M3a per input, one caller: locks {locks_time:?}, actor {actor_time:?}");
}

/// A `stop` behind a slow voice call and 20 inputs: both designs apply the
/// inputs one at a time, so both wait for the voice.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measure"]
async fn m3b_stop_behind_a_slow_voice_call() {
    for delay_ms in [50_u64, 200] {
        let locks =
            ListenController::new(slow(delay_ms), EventBus::new(), ListenTimeouts::default());
        locks.wake(WakeSource::WakeWord).await;
        let pause = {
            let locks = Arc::clone(&locks);
            tokio::spawn(async move { locks.pause().await })
        };
        tokio::time::sleep(Duration::from_millis(5)).await;
        let others: Vec<_> = (0..20)
            .map(|_| {
                let locks = Arc::clone(&locks);
                tokio::spawn(async move { locks.on_activity().await })
            })
            .collect();
        let asked = Instant::now();
        locks.stop().await;
        let locks_wait = asked.elapsed();
        pause.await.unwrap();
        for other in others {
            other.await.unwrap();
        }

        let actor = ListenActor::new(slow(delay_ms), EventBus::new(), ListenTimeouts::default());
        actor.wake(WakeSource::WakeWord).await;
        let pause = {
            let actor = Arc::clone(&actor);
            tokio::spawn(async move { actor.pause().await })
        };
        tokio::time::sleep(Duration::from_millis(5)).await;
        let others: Vec<_> = (0..20)
            .map(|_| {
                let actor = Arc::clone(&actor);
                tokio::spawn(async move { actor.on_activity().await })
            })
            .collect();
        let asked = Instant::now();
        actor.stop().await;
        let actor_wait = asked.elapsed();
        pause.await.unwrap();
        for other in others {
            other.await.unwrap();
        }
        eprintln!(
            "M3b voice call {delay_ms} ms, stop() behind a pause and 20 inputs: locks {locks_wait:?}, actor {actor_wait:?}"
        );
    }
}

/// A voice that never answers: what a full queue does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measure"]
async fn m3c_a_stuck_voice_and_a_full_queue() {
    let stuck = || slow(3_600_000);
    // Locks: the pause holds `order` inside the voice call.
    let locks = ListenController::new(stuck(), EventBus::new(), ListenTimeouts::default());
    // The wake must reach Active first: use a fast voice for it.
    let fast = ListenController::new(slow(0), EventBus::new(), ListenTimeouts::default());
    fast.wake(WakeSource::WakeWord).await;
    drop(fast);
    let _ = locks;
    let actor = ListenActor::new(stuck(), EventBus::new(), ListenTimeouts::default());
    // The first wake goes into the stuck voice call and stays there.
    let first = {
        let actor = Arc::clone(&actor);
        tokio::spawn(async move { actor.wake(WakeSource::WakeWord).await })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    let accepted = (0..200).filter(|_| actor.on_speech_start()).count();
    eprintln!(
        "M3c actor, voice stuck: of 200 `on_speech_start()` (try_send), {accepted} queued, {} dropped (queue {})",
        200 - accepted,
        jarvis_core::listen_actor::QUEUE
    );
    let mut waiting = 0;
    for _ in 0..3 {
        let actor = Arc::clone(&actor);
        let mut call = tokio::spawn(async move { actor.on_activity().await });
        if tokio::time::timeout(Duration::from_millis(100), &mut call)
            .await
            .is_err()
        {
            waiting += 1;
        }
        call.abort();
    }
    eprintln!(
        "M3c actor, voice stuck: {waiting} of 3 `on_activity().await` still waiting after 100 ms (a full queue makes the sender wait)"
    );
    first.abort();

    // Locks: the same stuck voice; `on_speech_start` takes only `timers`.
    let locks = ListenController::new(stuck(), EventBus::new(), ListenTimeouts::default());
    let first = {
        let locks = Arc::clone(&locks);
        tokio::spawn(async move { locks.wake(WakeSource::WakeWord).await })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    let started = Instant::now();
    for _ in 0..200 {
        locks.on_speech_start();
    }
    eprintln!(
        "M3c locks, voice stuck: 200 `on_speech_start()` returned in {:?}, none dropped, none waited; `state()` = {:?}",
        started.elapsed(),
        locks.state()
    );
    first.abort();
}

//! What a `settings.set` may not break: an answer, the request
//! that follows it, and a change already under way.

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::permissions as gates;
use crate::support::settings_tool as rig;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use fakes::{Answer, calls, says};
use futures::stream::BoxStream;
use futures::{FutureExt, StreamExt};
use gates::settings;
use jarvis_core::{AddedProfile, Profiles, ShortcutKeys};
use jarvis_protocol::{
    CommandError, Engine, EngineError, EngineEvent, Event, EventEnvelope, LatencyStats,
    ModelProfile, ModelProfileId, NoticeLevel, PluginEngineSpec, PluginId, PluginNoticeMessage,
    ShortcutAction, TurnContext, TurnStatus,
};
use parking_lot::Mutex;
use rig::{set, setup, setup_with_engine, setup_with_profiles};
use support::{FakeProfiles, ask, eventually, until, until_ended};
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

/// The profile's answer, left open after the call: the turn still runs.
fn still_answering() -> Answer {
    Answer::Hang(fakes::text(&["Je passe au rapide.", " Un instant"]))
}

#[tokio::test]
async fn an_interrupted_answer_leaves_the_profile() {
    let mut s = setup(
        vec![set("profile", "\"light\""), still_answering()],
        settings(),
        "",
    )
    .await;
    let turn = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    s.orchestrator.interrupt(&turn).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;

    assert_eq!(s.profiles.selected(), Vec::<ModelProfileId>::new());
}

#[tokio::test]
async fn the_switch_waits_for_a_request_made_meanwhile() {
    let mut s = setup(
        vec![
            set("profile", "\"light\""),
            still_answering(),
            still_answering(),
        ],
        settings(),
        "",
    )
    .await;
    let first = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    // The first answer ends, and the next request is there before the
    // switch looks: published by hand, to order the two.
    s.bus.publish(
        Some(first),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    let next = s.orchestrator.submit(ask("Et l'heure ?")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        s.profiles.selected(),
        Vec::<ModelProfileId>::new(),
        "the request is cut"
    );

    s.orchestrator.interrupt(&next).await.unwrap();
    let profiles = s.profiles.clone();
    eventually(|| profiles.selected() == [ModelProfileId::new("light")]).await;
}

/// Profiles that switch the way `ProfileManager` does: `select` answers at
/// once while the switch runs on, and a second switch meanwhile is refused.
#[derive(Debug)]
struct SwitchingProfiles {
    active: Mutex<ModelProfile>,
    selected: Mutex<Vec<ModelProfileId>>,
    attempts: AtomicUsize,
    switching: AtomicBool,
    switch_running: watch::Sender<bool>,
}

impl SwitchingProfiles {
    /// The profiles of the tests, `standard` active.
    fn new() -> Self {
        Self {
            active: Mutex::new(fakes::profile()),
            selected: Mutex::new(Vec::new()),
            attempts: AtomicUsize::new(0),
            switching: AtomicBool::new(false),
            switch_running: watch::Sender::new(true),
        }
    }

    /// The profiles whose switch was accepted.
    fn selected(&self) -> Vec<ModelProfileId> {
        self.selected.lock().clone()
    }

    /// How many switches were asked for, refused ones included.
    fn attempts(&self) -> usize {
        self.attempts.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Profiles for SwitchingProfiles {
    fn active(&self) -> ModelProfile {
        self.active.lock().clone()
    }

    fn all(&self) -> Vec<ModelProfile> {
        vec![fakes::profile(), support::FakeProfiles::light()]
    }

    async fn add(&self, path: &str) -> Result<AddedProfile, CommandError> {
        Ok(AddedProfile {
            profile: ModelProfile::custom(path),
            exceeds_card: false,
        })
    }

    fn switch_running(&self) -> watch::Receiver<bool> {
        self.switch_running.subscribe()
    }

    async fn select(&self, profile: &ModelProfileId) -> Result<(), CommandError> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        if self.switching.swap(true, Ordering::AcqRel) {
            return Err(CommandError::InvalidArgument {
                reason: "a model switch is already running".to_owned(),
            });
        }
        self.selected.lock().push(profile.clone());
        // The switch runs on: the profile in use changes later, so a second
        // `select` coming now is refused, as `ProfileManager` refuses it.
        Ok(())
    }
}

/// Drains what the bus published so far.
fn drain(events: &mut tokio::sync::broadcast::Receiver<EventEnvelope>) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    while let Ok(envelope) = events.try_recv() {
        seen.push(envelope);
    }
    seen
}

/// Whether a false failure warning was said.
fn warned(events: &[EventEnvelope]) -> bool {
    events.iter().any(|envelope| {
        matches!(
            &envelope.event,
            Event::Notice { notice } if notice.level == NoticeLevel::Warning
        )
    })
}

/// The last profile asked for in one answer wins: `light` then `standard`,
/// the profile in use, leaves it in use and asks for no switch.
#[tokio::test]
async fn the_last_profile_asked_in_one_answer_wins() {
    let mut s = setup_with_profiles(
        vec![
            calls(&[
                ("settings.set", r#"{"key":"profile","value":"light"}"#),
                ("settings.set", r#"{"key":"profile","value":"standard"}"#),
            ]),
            says(&["Je reste sur standard."]),
        ],
        settings(),
        "",
        Arc::new(SwitchingProfiles::new()),
    )
    .await;
    let turn = s
        .orchestrator
        .submit(ask("Passe au rapide, puis reviens"))
        .await
        .unwrap();
    let mut seen = until_ended(&mut s.events, &turn).await;
    // Let the waiting task see the answer end before judging it.
    tokio::time::sleep(Duration::from_millis(100)).await;
    seen.extend(drain(&mut s.events));

    assert_eq!(
        s.profiles.selected(),
        Vec::<ModelProfileId>::new(),
        "the profile in use was asked for again"
    );
    assert!(!warned(&seen), "a false failure warning was said");
}

/// Twice the same profile in one answer asks for one switch, not two, and
/// says no warning.
#[tokio::test]
async fn asking_twice_for_one_profile_switches_once_without_a_warning() {
    let mut s = setup_with_profiles(
        vec![
            calls(&[
                ("settings.set", r#"{"key":"profile","value":"light"}"#),
                ("settings.set", r#"{"key":"profile","value":"light"}"#),
            ]),
            says(&["Je passe au rapide."]),
        ],
        settings(),
        "",
        Arc::new(SwitchingProfiles::new()),
    )
    .await;
    let turn = s
        .orchestrator
        .submit(ask("Passe au rapide et reste-y"))
        .await
        .unwrap();
    let mut seen = until_ended(&mut s.events, &turn).await;
    let profiles = s.profiles.clone();
    eventually(|| !profiles.selected().is_empty()).await;
    // Leaves time for a second request, if one is sent, to reach `select`.
    tokio::time::sleep(Duration::from_millis(100)).await;
    seen.extend(drain(&mut s.events));

    assert_eq!(
        s.profiles.selected(),
        [ModelProfileId::new("light")],
        "the last profile asked for"
    );
    assert_eq!(s.profiles.attempts(), 1, "a second switch was asked for");
    assert!(!warned(&seen), "a false failure warning was said");
}

/// A model takes time to load: the user can still ask and interrupt
/// meanwhile.
#[tokio::test]
async fn a_switch_under_way_blocks_no_request() {
    let s = setup_with_profiles(
        vec![
            set("profile", "\"light\""),
            says(&["Je passe au rapide."]),
            still_answering(),
        ],
        settings(),
        "",
        // Never publishes `profile.changed`: the switch stays under way.
        Arc::new(SwitchingProfiles::new()),
    )
    .await;
    s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    let profiles = s.profiles.clone();
    eventually(|| !profiles.selected().is_empty()).await;

    tokio::time::timeout(Duration::from_secs(2), async {
        let next = s.orchestrator.submit(ask("Et l'heure ?")).await.unwrap();
        s.orchestrator.interrupt(&next).await.unwrap();
    })
    .await
    .expect("the switch holds the requests");
}

/// A request made while the change still waits follows the same rule: an
/// interrupted answer leaves the profile.
#[tokio::test]
async fn an_interrupted_later_request_leaves_the_profile() {
    let mut s = setup(
        vec![
            set("profile", "\"light\""),
            still_answering(),
            set("profile", "\"light\""),
            still_answering(),
        ],
        settings(),
        "",
    )
    .await;
    let first = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    // As in `the_switch_waits_for_a_request_made_meanwhile`.
    s.bus.publish(
        Some(first),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    let next = s
        .orchestrator
        .submit(ask("Au rapide, j'ai dit"))
        .await
        .unwrap();
    until(&mut s.events, |envelope| {
        envelope.turn_id.as_ref() == Some(&next)
            && matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    s.orchestrator.interrupt(&next).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    assert_eq!(s.profiles.selected(), Vec::<ModelProfileId>::new());
}

/// The first turn ignores its cancel and ends only once released; the later
/// ones run on the agent loop.
struct HeldFirstTurn {
    inner: Arc<dyn Engine>,
    release: Mutex<Option<oneshot::Receiver<()>>>,
}

#[async_trait]
impl Engine for HeldFirstTurn {
    fn run_turn(
        &self,
        context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        match self.release.lock().take() {
            Some(release) => release
                .into_stream()
                .filter_map(|_released| futures::future::ready(None))
                .boxed(),
            None => self.inner.run_turn(context, cancel),
        }
    }

    async fn register(&self, plugin: PluginEngineSpec) -> Result<(), EngineError> {
        self.inner.register(plugin).await
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        self.inner.unregister(plugin_id).await;
    }

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        self.inner.take_notices()
    }
}

/// The model about to be replaced may still serve an interrupted turn: the
/// switch waits for it, and holds no request meanwhile (ADR-0165).
#[tokio::test]
async fn the_switch_waits_for_a_draining_turn_and_blocks_no_request() {
    let (release, held) = oneshot::channel();
    let mut s = setup_with_engine(
        vec![
            set("profile", "\"light\""),
            says(&["Je passe au rapide."]),
            still_answering(),
        ],
        settings(),
        "",
        Arc::new(FakeProfiles::new()),
        |inner| {
            Arc::new(HeldFirstTurn {
                inner,
                release: Mutex::new(Some(held)),
            })
        },
    )
    .await;
    // Interrupted by the next request, and still draining.
    s.orchestrator.submit(ask("Bonjour")).await.unwrap();
    let asking = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    until_ended(&mut s.events, &asking).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        s.profiles.selected(),
        Vec::<ModelProfileId>::new(),
        "switched under a draining turn"
    );

    tokio::time::timeout(Duration::from_secs(2), async {
        let next = s.orchestrator.submit(ask("Et l'heure ?")).await.unwrap();
        s.orchestrator.interrupt(&next).await.unwrap();
    })
    .await
    .expect("the waiting switch holds the requests");

    // A change published before the switch is asked for, as from the HUD,
    // says nothing of its outcome.
    s.bus.publish(
        None,
        Event::ProfileChanged {
            profile: ModelProfileId::new("standard"),
        },
    );
    release.send(()).unwrap();
    let profiles = s.profiles.clone();
    eventually(|| profiles.selected() == [ModelProfileId::new("light")]).await;
    s.bus.publish(
        None,
        Event::ProfileChanged {
            profile: ModelProfileId::new("light"),
        },
    );
    until(&mut s.events, |envelope| {
        matches!(&envelope.event, Event::Notice { notice } if notice.text.contains("léger"))
    })
    .await;
}

/// A later request that asks for a profile and is cut while the switch waits
/// for the drain leaves the profile, also when the conversation is closed
/// meanwhile and takes the cut request out of the session.
#[tokio::test]
async fn a_request_cut_while_the_switch_drains_leaves_the_profile() {
    for then_close in [false, true] {
        let (release, held) = oneshot::channel();
        let mut s = setup_with_engine(
            vec![
                set("profile", "\"light\""),
                says(&["Je passe au rapide."]),
                set("profile", "\"light\""),
                still_answering(),
            ],
            settings(),
            "",
            Arc::new(FakeProfiles::new()),
            |inner| {
                Arc::new(HeldFirstTurn {
                    inner,
                    release: Mutex::new(Some(held)),
                })
            },
        )
        .await;
        s.orchestrator.submit(ask("Bonjour")).await.unwrap();
        let asking = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
        until_ended(&mut s.events, &asking).await;
        // The switch now waits for the first turn to drain.
        tokio::time::sleep(Duration::from_millis(100)).await;

        let cut = s
            .orchestrator
            .submit(ask("Au rapide, j'ai dit"))
            .await
            .unwrap();
        until(&mut s.events, |envelope| {
            envelope.turn_id.as_ref() == Some(&cut)
                && matches!(envelope.event, Event::TurnDelta { .. })
        })
        .await;
        s.orchestrator.interrupt(&cut).await.unwrap();
        let orchestrator = Arc::clone(&s.orchestrator);
        // The close waits for the drain too, ahead of or behind the switch.
        let closing = tokio::spawn(async move {
            if then_close {
                orchestrator.close_session().await;
            }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        release.send(()).unwrap();
        closing.await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;

        assert_eq!(
            s.profiles.selected(),
            Vec::<ModelProfileId>::new(),
            "closed: {then_close}"
        );
    }
}

/// Shortcuts the system takes its time to register.
#[derive(Default)]
struct SlowKeys {
    asked: Notify,
    accept: Notify,
    done: AtomicBool,
}

#[async_trait]
impl ShortcutKeys for SlowKeys {
    async fn set_keys(
        self: Arc<Self>,
        _action: ShortcutAction,
        _keys: String,
    ) -> Result<(), CommandError> {
        self.asked.notify_one();
        self.accept.notified().await;
        self.done.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn an_interrupted_turn_never_leaves_a_change_half_done() {
    let s = setup(
        vec![set("shortcutPause", "\"Control+Alt+KeyS\"")],
        settings(),
        "",
    )
    .await;
    let keys = Arc::new(SlowKeys::default());
    s.orchestrator.bind_shortcuts(&keys);
    let turn = s
        .orchestrator
        .submit(ask("Change le raccourci"))
        .await
        .unwrap();
    keys.asked.notified().await;

    s.orchestrator.interrupt(&turn).await.unwrap();
    keys.accept.notify_one();

    let done = keys.clone();
    eventually(|| done.done.load(Ordering::SeqCst)).await;
}

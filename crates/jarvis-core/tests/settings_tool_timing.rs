//! What a `settings.set` may not break (JAR-192): an answer, the request
//! that follows it, and a change already under way.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod gates;
#[path = "support/settings_tool.rs"]
mod rig;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use fakes::Answer;
use gates::settings;
use jarvis_core::ShortcutKeys;
use jarvis_protocol::{
    CommandError, Event, LatencyStats, ModelProfileId, ShortcutAction, TurnStatus, ValidationMode,
};
use rig::{set, setup};
use support::{ask, eventually, until};
use tokio::sync::Notify;

/// The profile's answer, left open after the call: the turn still runs.
fn still_answering() -> Answer {
    Answer::Hang(fakes::text(&["Je passe"]))
}

#[tokio::test]
async fn an_interrupted_answer_leaves_the_profile() {
    let mut s = setup(
        vec![set("profile", "\"light\""), still_answering()],
        settings(ValidationMode::Sensitive),
        "",
    )
    .await;
    let turn = s.orchestrator.submit(ask("Passe au rapide")).await;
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
        settings(ValidationMode::Sensitive),
        "",
    )
    .await;
    let first = s.orchestrator.submit(ask("Passe au rapide")).await;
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
    let next = s.orchestrator.submit(ask("Et l'heure ?")).await;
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
        vec![set("shortcutStop", "\"Control+Alt+KeyS\"")],
        settings(ValidationMode::Sensitive),
        "",
    )
    .await;
    let keys = Arc::new(SlowKeys::default());
    s.orchestrator.bind_shortcuts(&keys);
    let turn = s.orchestrator.submit(ask("Change le raccourci")).await;
    keys.asked.notified().await;

    s.orchestrator.interrupt(&turn).await.unwrap();
    keys.accept.notify_one();

    let done = keys.clone();
    eventually(|| done.done.load(Ordering::SeqCst)).await;
}

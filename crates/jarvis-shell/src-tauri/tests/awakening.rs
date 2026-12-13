//! Jarvis through the first-launch journey, as the shell assembles it:
//! while the journey is open he hears his name without listening, and loads
//! no model; once it ends, the model starts, then is ready, and a wake opens
//! the listening.

#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

#[path = "support/fake_llama.rs"]
mod fake_llama;
#[path = "support/port.rs"]
mod port;
#[path = "support/shell.rs"]
mod shell;

use std::sync::Arc;

use jarvis_protocol::{
    Command, CommandOutcome, Event, InstallPhase, ListenState, ModelHealth, WakeSource,
};
use shell::{assemble, setup_at, until, until_health};

#[tokio::test]
async fn jarvis_sleeps_through_the_journey_then_loads_the_model_once_it_ends() {
    // The journey reopens on its last step, the model's file installed.
    let setup = setup_at("ready");
    let jarvis = Arc::new(assemble(&setup).unwrap());
    let mut events = jarvis.bus().subscribe();
    // Every event of the journey, read once it is over.
    let mut journey = jarvis.bus().subscribe();
    let starting = tokio::spawn({
        let jarvis = Arc::clone(&jarvis);
        async move { jarvis.start().await }
    });
    until(&mut events, |event| {
        matches!(event, Event::ModelsState { install } if install.phase == InstallPhase::Ready)
            .then_some(())
    })
    .await;

    // The name heard during the journey is shown, and opens no conversation.
    let woke = jarvis.handle(Command::ListenWake).await.unwrap();
    assert_eq!(woke, CommandOutcome::Accepted);
    until(&mut events, |event| {
        matches!(
            event,
            Event::ListenWoke {
                source: WakeSource::Shortcut
            }
        )
        .then_some(())
    })
    .await;
    assert_eq!(jarvis.orchestrator().listen_state(), ListenState::Idle);
    // Nothing loads while the journey is open: no `starting`, no failure.
    let seen: Vec<Event> = std::iter::from_fn(|| journey.try_recv().ok())
        .map(|envelope| envelope.event)
        .collect();
    assert!(
        !seen
            .iter()
            .any(|event| matches!(event, Event::ModelHealth { health }
            if *health != ModelHealth::Stopped)),
        "the model moved during the journey: {seen:?}"
    );
    assert_eq!(jarvis.status().model, ModelHealth::Stopped);

    let finished = jarvis.handle(Command::OnboardingFinish).await.unwrap();
    assert!(
        matches!(&finished, CommandOutcome::Onboarding { onboarding } if !onboarding.open),
        "{finished:?}"
    );
    until_health(&mut events, &ModelHealth::Starting).await;
    until_health(&mut events, &ModelHealth::Ready).await;
    starting.await.unwrap().unwrap();

    jarvis.handle(Command::ListenWake).await.unwrap();
    assert_eq!(jarvis.orchestrator().listen_state(), ListenState::Active);
    jarvis.stop().await;
}

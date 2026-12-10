//! The direct commands that change something that lasts (JAR-191):
//! « nouvelle conversation » closes the session and goes on listening,
//! « coupe ta voix » and « reparle » turn the spoken answers off and on as
//! `voice.output` does. Each is confirmed by a notice, never said aloud once
//! the voice is cut.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use fakes::{FakeTools, says};
use jarvis_protocol::{EngineEvent, Event, EventEnvelope, Lang, ListenState, Notice, TurnStatus};
use support::{
    DrivenEngine, ask, done, eventually, said, setup, setup_engine_with_voice, spoken_turn, until,
    until_ended, wake,
};
use tokio::sync::broadcast;

/// The events until the next notice, and that notice.
async fn notice(events: &mut broadcast::Receiver<EventEnvelope>) -> (Vec<Event>, Notice) {
    let seen = until(events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    let mut seen: Vec<Event> = seen.into_iter().map(|envelope| envelope.event).collect();
    match seen.pop() {
        Some(Event::Notice { notice }) => (seen, notice),
        other => panic!("not a notice: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_new_conversation_closes_the_session_and_goes_on_listening() {
    let mut s = setup(
        vec![says(&["Il fait beau."]), says(&["Bonjour."])],
        FakeTools::new(&[]),
        false,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    spoken_turn(&mut s, "Quel temps fait-il ?", Lang::Fr).await;
    let closed = s.orchestrator.session_id().unwrap();

    // Near the end of the follow-up window (20 s).
    tokio::time::sleep(Duration::from_secs(19)).await;
    s.voice
        .emit(said("Jarvis, nouvelle conversation.", Lang::Fr));
    let (_, shown) = notice(&mut s.events).await;
    assert_eq!(shown.text, "Nouvelle conversation.");
    assert!(!shown.spoken);
    assert_eq!(s.orchestrator.session_id(), None);
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    assert_eq!(s.model.requests().len(), 1);

    // A window opened again: the next request needs no « Jarvis », and
    // starts a session of its own, without the closed one's turns.
    tokio::time::sleep(Duration::from_secs(19)).await;
    spoken_turn(&mut s, "Bonjour.", Lang::Fr).await;
    assert_ne!(s.orchestrator.session_id(), Some(closed.clone()));
    assert_eq!(s.orchestrator.session().turns.len(), 1);
    s.sessions.flush().await;
    // The closed one stays in the history.
    let kept = s.history.session(&closed).unwrap();
    assert_eq!(kept.turns.len(), 1);
}

#[tokio::test]
async fn muting_by_voice_does_what_voice_output_does_and_says_nothing() {
    let mut s = setup(vec![says(&["Il fait beau."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let stops = s.voice.stops();

    s.voice.emit(said("Coupe ta voix.", Lang::Fr));
    let (before, shown) = notice(&mut s.events).await;
    assert!(before.contains(&Event::VoiceOutput { enabled: false }));
    assert_eq!(shown.text, "Ma voix est coupée : je réponds par écrit.");
    assert!(!shown.spoken);
    assert!(!s.orchestrator.voice_output());
    assert!(s.voice.stops() > stops);
    eventually(|| !s.settings.voice_output()).await;

    spoken_turn(&mut s, "Quel temps fait-il ?", Lang::Fr).await;
    assert_eq!(s.voice.spoken(), Vec::new());
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test]
async fn unmuting_by_voice_speaks_again_and_marks_its_confirmation_spoken() {
    let mut s = setup(vec![says(&["Sunny."])], FakeTools::new(&[]), false);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    s.voice.emit(said("Voice on.", Lang::En));
    let (before, shown) = notice(&mut s.events).await;
    assert!(before.contains(&Event::VoiceOutput { enabled: true }));
    assert_eq!(shown.text, "My voice is back on.");
    assert!(shown.spoken);
    assert!(s.orchestrator.voice_output());
    eventually(|| s.settings.voice_output()).await;

    spoken_turn(&mut s, "What's the weather?", Lang::En).await;
    eventually(|| !s.voice.spoken().is_empty()).await;
}

#[tokio::test]
async fn a_slow_disk_delays_neither_the_confirmation_nor_what_is_said_next() {
    let mut s = setup(vec![says(&["Hello."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let release = s.settings.hold_next_save();

    s.voice.emit(said("Mute your voice.", Lang::En));
    let (_, shown) = notice(&mut s.events).await;
    assert_eq!(shown.text, "My voice is off: I'll answer in writing.");
    // Handled while the record is still held.
    spoken_turn(&mut s, "Say hello.", Lang::En).await;
    assert_eq!(s.settings.saves(), 0);

    // The end of Jarvis waits for the record.
    let mut flushed = std::pin::pin!(s.orchestrator.flush_settings());
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut flushed)
            .await
            .is_err()
    );
    release.send(()).unwrap();
    flushed.await;
    assert_eq!(s.settings.saves(), 1);
    assert!(!s.settings.voice_output());
}

#[tokio::test(start_paused = true)]
async fn the_next_request_after_a_voice_cut_needs_no_name() {
    let mut s = setup(vec![says(&["Il fait beau."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    // Near the end of the wake's window (8 s).
    tokio::time::sleep(Duration::from_secs(7)).await;
    s.voice.emit(said("Coupe ta voix.", Lang::Fr));
    notice(&mut s.events).await;
    tokio::time::sleep(Duration::from_secs(19)).await;
    spoken_turn(&mut s, "Quel temps fait-il ?", Lang::Fr).await;
}

#[tokio::test]
async fn muting_by_voice_leaves_the_running_turn_alone() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), true);
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    let turn_id = orchestrator.submit(ask("météo")).await;

    voice.emit(said("Réponds par écrit.", Lang::Fr));
    notice(&mut events).await;
    assert_eq!(orchestrator.active_turn(), Some(turn_id.clone()));
    engine.send(EngineEvent::TextDelta("Il fait beau.".into()));
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    assert!(matches!(
        seen.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Done,
            ..
        }
    ));
    assert_eq!(voice.spoken(), Vec::new());
}

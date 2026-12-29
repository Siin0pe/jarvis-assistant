//! What a test sends to an orchestrator and reads back from its bus: a
//! request, a transcript, a wake, and the events until one is found.

use std::time::Duration;

use jarvis_core::Orchestrator;
use jarvis_protocol::{
    Command, CommandOutcome, Event, EventEnvelope, Lang, ListenState, TurnId, UserInput,
    VoiceEvent, WakeSource,
};
use tokio::sync::broadcast;

use super::clock::NOW_MS;
use super::setup::Setup;

/// A typed request.
pub(crate) fn ask(text: &str) -> UserInput {
    UserInput::Text {
        attachments: None,
        text: text.into(),
    }
}

/// A transcript of `text` said in `lang`, its speech ended at [`NOW_MS`].
pub(crate) fn said(text: &str, lang: Lang) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.into(),
        lang,
        speech_start_ms: Some(jarvis_protocol::Timestamp::new(NOW_MS)),
        speech_end_ms: jarvis_protocol::Timestamp::new(NOW_MS),
    }
}

/// Wakes Jarvis with the shortcut (`listen.wake`), as the wake word does,
/// and reads the `listen.state` and `listen.woke` it publishes: a spoken
/// request counts only once Jarvis listens (EF-25).
pub(crate) async fn wake(
    orchestrator: &Orchestrator,
    events: &mut broadcast::Receiver<EventEnvelope>,
) {
    assert_eq!(
        orchestrator.try_handle(Command::ListenWake).await,
        Ok(CommandOutcome::Accepted)
    );
    woke(events, WakeSource::Shortcut).await;
    assert_eq!(orchestrator.listen_state(), ListenState::Active);
}

/// Reads the events of a wake that opened or resumed the conversation:
/// `listen.state` ACTIVE, then `listen.woke` from `source`.
pub(crate) async fn woke(
    events: &mut broadcast::Receiver<EventEnvelope>,
    source: WakeSource,
) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    while seen.len() < 2 {
        let envelope = next(events).await;
        if matches!(envelope.event, Event::ListenPartial { .. }) {
            continue;
        }
        seen.push(envelope);
    }
    assert_eq!(
        seen[0].event,
        Event::ListenState {
            state: ListenState::Active
        }
    );
    assert_eq!(seen[1].event, Event::ListenWoke { source });
    seen
}

/// Says `text` in `lang` and waits for the turn it starts to end.
pub(crate) async fn spoken_turn(s: &mut Setup, text: &str, lang: Lang) -> TurnId {
    s.voice.emit(said(text, lang));
    let started = loop {
        let envelope = next(&mut s.events).await;
        if matches!(envelope.event, Event::ListenPartial { .. }) {
            continue;
        }
        break envelope;
    };
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: text.into(),
                lang
            },
            lang,
        }
    );
    let turn_id = started.turn_id.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    turn_id
}

/// Waits until `done` holds, for 5 s at most.
pub(crate) async fn eventually(done: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never happened");
}

/// The next event, within 5 s.
pub(crate) async fn next(events: &mut broadcast::Receiver<EventEnvelope>) -> EventEnvelope {
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("no event")
        .expect("bus closed")
}

/// Events until the first that `wanted` accepts, included.
pub(crate) async fn until(
    events: &mut broadcast::Receiver<EventEnvelope>,
    wanted: impl Fn(&EventEnvelope) -> bool,
) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    loop {
        let envelope = next(events).await;
        let found = wanted(&envelope);
        seen.push(envelope);
        if found {
            return seen;
        }
    }
}

/// Events until the `turn.ended` of `turn_id`, included.
pub(crate) async fn until_ended(
    events: &mut broadcast::Receiver<EventEnvelope>,
    turn_id: &TurnId,
) -> Vec<EventEnvelope> {
    until(events, |envelope| {
        matches!(envelope.event, Event::TurnEnded { .. })
            && envelope.turn_id.as_ref() == Some(turn_id)
    })
    .await
}

/// A short name for an event, to compare sequences.
pub(crate) fn kind(event: &Event) -> &'static str {
    match event {
        Event::TurnStarted { .. } => "started",
        Event::TurnDelta { .. } => "delta",
        Event::TurnWorking => "working",
        Event::ToolCall { .. } => "call",
        Event::ToolResult { .. } => "result",
        Event::UiShow { .. } => "ui",
        Event::TurnEnded { .. } => "ended",
        Event::SpeechState { .. } => "speech",
        _ => "other",
    }
}

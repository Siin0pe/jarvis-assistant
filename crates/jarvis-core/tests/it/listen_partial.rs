//! The partial transcript through the orchestrator: shown while a window
//! the user opened listens, cleared after the final request, and nothing
//! outside such a window or at rest.

use crate::support::fakes::{FakeTools, says};
use crate::support::orchestrator::{next, setup, wake};

use jarvis_protocol::{Event, Lang, Timestamp, VoiceEvent};

#[tokio::test]
async fn a_partial_is_published_in_a_window_and_cleared_after_the_final() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    s.voice.emit(VoiceEvent::Partial { text: "bon".into() });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenPartial { text: "bon".into() }
    );
    // Sounds alone are not shown.
    s.voice.emit(VoiceEvent::Partial { text: "euh".into() });
    assert!(s.events.try_recv().is_err());

    s.voice.emit(VoiceEvent::Final {
        text: "bonjour".into(),
        lang: Lang::Fr,
        speech_start_ms: Some(Timestamp::new(0)),
        speech_end_ms: Timestamp::new(0),
    });
    assert!(matches!(
        next(&mut s.events).await.event,
        Event::TurnStarted { .. }
    ));
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenPartial {
            text: String::new()
        }
    );
}

#[tokio::test]
async fn no_partial_is_published_at_rest_but_an_empty_one_passes() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.emit(VoiceEvent::Partial {
        text: "bonjour".into(),
    });
    assert!(s.events.try_recv().is_err());
    s.voice.emit(VoiceEvent::Partial {
        text: String::new(),
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenPartial {
            text: String::new()
        }
    );
}

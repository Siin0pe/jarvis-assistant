//! The voice service behind `VoiceLink`, on fake parts:
//! CI machines have no sound device. A voice that fails to start says so in
//! `voice.health` and refuses to speak; one that starts speaks a turn and
//! ends it; an utterance heard while the conversation is active reaches the
//! recognizer and the core; a voice over Jarvis cuts him, his own echo does
//! not; the wake word wakes him at rest.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{
    CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceHealth, VoiceLink,
    VoiceMode,
};
use jarvis_voice::VoiceServiceClient;

use crate::support::service as fakes;
use fakes::{FakeParts, Start, failed, microphone, next, say, utterance};

#[tokio::test]
async fn a_voice_that_fails_to_start_says_so_and_refuses_to_speak() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Fails, Start::Works)));
    let mut events = voice.take_events().unwrap();
    // The voices are listed from the parts, with no voice loaded.
    assert_eq!(voice.voices().await.unwrap(), fakes::voices());

    let health = voice.start(&CoreSettings::default()).await;

    assert!(failed(&health, "not installed"), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });
    let spoken = voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await;
    assert!(
        matches!(&spoken, Err(VoiceError::Device(reason)) if reason.contains("not installed")),
        "{spoken:?}"
    );
    // The other commands still answer: Jarvis stays usable.
    voice.end_turn(TurnId::new("t1")).await;
    voice.stop().await;
    assert!(voice.set_mode(VoiceMode::Muted).await.is_ok());
    assert_eq!(voice.input_devices().await, vec![microphone()]);
    assert_eq!(voice.voices().await.unwrap(), fakes::voices());
}

#[tokio::test]
async fn a_listening_chain_that_fails_is_a_failure_while_speech_works() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Fails)));
    let health = voice.start(&CoreSettings::default()).await;
    assert!(failed(&health, "fake detector"), "{health:?}");
    voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();
}

#[tokio::test]
async fn no_microphone_is_no_device_and_the_answers_are_still_spoken() {
    let voice =
        VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::NoMicrophone)));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::NoDevice
    );
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::NoDevice
        }
    );
    voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();
}

/// The recognizer loads first on the listening thread (Nemotron: 17.5 s
/// on the reference machine). The voice is `ready` only once it has
/// loaded: the microphone opens then, so no request is lost to a microphone
/// nothing reads, and the voice speaks meanwhile.
#[tokio::test]
async fn the_voice_is_ready_once_the_recognizer_has_loaded_and_speaks_meanwhile() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let release = parts.hold_load();
    let loading = Arc::clone(&parts.loading);
    let microphone = Arc::clone(&parts.microphone);
    let voice = Arc::new(VoiceServiceClient::new(Arc::new(parts)));
    let starting = {
        let voice = Arc::clone(&voice);
        tokio::spawn(async move { voice.start(&CoreSettings::default()).await })
    };
    fakes::loading_began(&loading).await;
    tokio::time::sleep(Duration::from_millis(50)).await;

    assert!(
        !starting.is_finished(),
        "ready before the recognizer loaded"
    );
    assert!(
        microphone.sink.lock().is_none(),
        "the microphone opened before anything reads it"
    );
    voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();

    drop(release);
    assert_eq!(starting.await.unwrap(), VoiceHealth::Ready);
    assert!(microphone.sink.lock().is_some(), "the microphone is open");
}

/// A sentence spoken while the recognizer loads reaches the echo filter
/// once it has loaded: the voice speaks during the load, and its
/// echo heard after it must not cut it.
#[tokio::test]
async fn a_sentence_spoken_while_the_recognizer_loads_is_known_as_jarvis_s_echo() {
    let mut parts = FakeParts::new(Start::Works, Start::Works);
    parts.heard = "il fera beau";
    parts.sentence = Duration::from_secs(5);
    let release = parts.hold_load();
    let loading = Arc::clone(&parts.loading);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = Arc::new(VoiceServiceClient::new(Arc::new(parts)));
    let mut events = voice.take_events().unwrap();
    voice.set_mode(VoiceMode::Ptt).await.unwrap();
    let starting = {
        let voice = Arc::clone(&voice);
        tokio::spawn(async move { voice.start(&CoreSettings::default()).await })
    };
    fakes::loading_began(&loading).await;

    let turn = TurnId::new("t1");
    voice
        .speak("Il fera beau demain.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;
    fakes::sounds(&mut events, &turn).await;
    drop(release);
    assert_eq!(starting.await.unwrap(), VoiceHealth::Ready);
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );

    say(&sink, &utterance(600, 300)).await;
    let mut after = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
        after.push(event);
    }
    assert_eq!(after, [], "his own echo cut him");
}

/// A recognizer that cannot load is the voice's health, not one event
/// followed by `ready`.
#[tokio::test]
async fn a_recognizer_that_fails_to_load_is_the_voice_s_health() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    parts.no_recognizer.store(true, Ordering::SeqCst);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();

    let health = voice.start(&CoreSettings::default()).await;

    assert!(failed(&health, "speech recognition"), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });
    assert!(
        tokio::time::timeout(Duration::from_millis(200), events.recv())
            .await
            .is_err(),
        "another voice.health came"
    );
}

#[tokio::test]
async fn a_sentence_before_the_start_is_refused_as_starting() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Works)));
    let spoken = voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await;
    assert!(
        matches!(&spoken, Err(VoiceError::Device(reason)) if reason.contains("starting")),
        "{spoken:?}"
    );
}

#[tokio::test]
async fn a_started_voice_speaks_a_turn_and_ends_it() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Works)));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::Ready
    );
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );

    let turn = TurnId::new("t1");
    voice
        .speak("Bonjour.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;

    fakes::sounds(&mut events, &turn).await;
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::TtsEnded { turn_id: turn }
    );
}

#[tokio::test]
async fn an_utterance_in_an_active_conversation_reaches_the_core() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let fed = Arc::clone(&parts.fed);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_listen_state(ListenState::Active).await;
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    // 400 ms of speech, then the silence that ends the utterance.
    say(&sink, &utterance(400, 1_500)).await;

    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    // The text shows while the sentence is spoken.
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Partial {
            text: "bonjour".into()
        }
    );
    // « bonjour » does not name Jarvis: no wake (ADR-0080).
    let VoiceEvent::Final { text, lang, .. } = next(&mut events).await else {
        panic!("no voice.final");
    };
    assert_eq!((text.as_str(), lang), ("bonjour", Lang::Fr));
    // The recognizer heard the utterance's 6 400 samples of speech.
    assert!(fed.load(Ordering::SeqCst) >= 6_400, "{fed:?}");
}

#[tokio::test]
async fn nothing_is_heard_while_no_conversation_is_active() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let fed = Arc::clone(&parts.fed);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_mode(VoiceMode::Ptt).await.unwrap(); // no name listened for either
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    say(&sink, &utterance(400, 1_500)).await;

    let heard = tokio::time::timeout(Duration::from_millis(300), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
    // Key released, the name not listened for: the recognizer is not fed.
    assert_eq!(fed.load(Ordering::SeqCst), 0);
}

/// At rest, the recognizer says `heard` of an utterance, with `settings`:
/// the events that follow, and the samples it was fed.
async fn heard_at_rest(heard: &'static str, settings: &CoreSettings) -> (Vec<VoiceEvent>, usize) {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let fed = Arc::clone(&parts.fed);
    let parts = FakeParts { heard, ..parts };
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(settings).await;
    next(&mut events).await; // voice.health
    say(&sink, &utterance(400, 1_500)).await;
    let mut seen = Vec::new();
    while let Ok(Some(event)) =
        tokio::time::timeout(Duration::from_millis(500), events.recv()).await
    {
        seen.push(event);
    }
    (seen, fed.load(Ordering::SeqCst))
}

#[tokio::test]
async fn a_call_at_rest_wakes_jarvis_with_its_request() {
    // ADR-0080: the name in the transcript.
    let (seen, _) = heard_at_rest("Jarvis, quelle heure est-il ?", &CoreSettings::default()).await;
    assert!(
        matches!(&seen[..], [VoiceEvent::Wake, VoiceEvent::Final { text, .. }] if text.contains("heure")),
        "{seen:?}"
    );
}

#[tokio::test]
async fn the_name_anywhere_at_rest_sends_the_whole_sentence() {
    let (seen, _) = heard_at_rest("Jarvis a dit qu'il pleuvrait", &CoreSettings::default()).await;
    assert!(
        matches!(&seen[..], [VoiceEvent::Wake, VoiceEvent::Final { text, .. }] if text == "Jarvis a dit qu'il pleuvrait"),
        "{seen:?}"
    );
}

#[tokio::test]
async fn a_call_in_a_conversation_opens_the_window_again() {
    // the name heard in a conversation is a wake as well, and the
    // whole text is the request.
    let parts = FakeParts {
        heard: "Jarvis, et demain ?",
        ..FakeParts::new(Start::Works, Start::Works)
    };
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_listen_state(ListenState::Active).await;
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health
    say(&sink, &utterance(400, 1_500)).await;
    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Partial {
            text: "Jarvis, et demain ?".into()
        }
    );
    assert_eq!(next(&mut events).await, VoiceEvent::Wake);
    let VoiceEvent::Final { text, .. } = next(&mut events).await else {
        panic!("no voice.final");
    };
    assert_eq!(text, "Jarvis, et demain ?");
}

#[tokio::test]
async fn a_sentence_without_the_name_at_rest_opens_nothing() {
    let (seen, fed) = heard_at_rest("j'arrive dans cinq minutes", &CoreSettings::default()).await;
    assert_eq!(seen, []);
    assert!(fed > 0, "at rest, every utterance is transcribed");
}

#[tokio::test]
async fn with_the_wake_word_off_the_name_wakes_nothing_and_nothing_is_transcribed() {
    let settings = CoreSettings {
        wake_word: false,
        ..CoreSettings::default()
    };
    let (seen, fed) = heard_at_rest("Jarvis, quelle heure est-il ?", &settings).await;
    assert_eq!(seen, []);
    assert_eq!(fed, 0);
}

/// Jarvis says a sentence of 5 s, then `audio` is said over him; returns
/// the events after `tts.started`, up to 1 s after the audio.
async fn over_jarvis(heard: &'static str, audio: &[f32]) -> Vec<VoiceEvent> {
    let mut parts = FakeParts::new(Start::Works, Start::Works);
    parts.heard = heard;
    parts.sentence = Duration::from_secs(5);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    // Push-to-talk, key up: no request, no wake word; only a barge-in can
    // come of what is said (EF-05).
    voice.set_mode(VoiceMode::Ptt).await.unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    let turn = TurnId::new("t1");
    voice
        .speak("Il fera beau demain.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;
    fakes::sounds(&mut events, &turn).await;

    say(&sink, audio).await;
    let mut after = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
        let barge_in = event == VoiceEvent::BargeIn;
        after.push(event);
        if barge_in {
            // The core answers a barge-in with a stop (§6.2).
            voice.stop().await;
        }
    }
    after
}

#[tokio::test]
async fn a_voice_over_jarvis_cuts_him() {
    let after = over_jarvis("stop", &utterance(600, 300)).await;
    // Cut at the first word, long before his 5 s: `tts.ended` follows.
    assert_eq!(after.first(), Some(&VoiceEvent::BargeIn), "{after:?}");
    assert!(
        after
            .iter()
            .any(|event| matches!(event, VoiceEvent::TtsEnded { .. })),
        "{after:?}"
    );
}

#[tokio::test]
async fn a_voice_over_jarvis_that_is_not_stop_does_not_cut_him() {
    let after = over_jarvis("attends", &utterance(600, 300)).await;
    assert!(!after.contains(&VoiceEvent::BargeIn), "{after:?}");
}

#[tokio::test]
async fn jarvis_s_own_echo_does_not_cut_him() {
    let after = over_jarvis("il fera beau", &utterance(600, 300)).await;
    assert_eq!(after, []);
}

#[tokio::test]
async fn a_microphone_plugged_after_the_start_is_opened_by_the_next_setting() {
    let parts = FakeParts::new(Start::Works, Start::NoMicrophone);
    let audio = Arc::clone(&parts.microphone);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::NoDevice
    );
    next(&mut events).await; // voice.health no_device

    audio.plugged.store(true, Ordering::SeqCst);
    assert_eq!(voice.input_devices().await, vec![microphone()]);
    let settings = CoreSettings {
        input_device: Some("mic".to_owned()),
        ..CoreSettings::default()
    };
    voice.configure(&settings).await.unwrap();

    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );
}

#[tokio::test]
async fn muted_before_the_start_the_microphone_is_never_opened() {
    let parts = FakeParts::new(Start::Works, Start::NoMicrophone);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    voice.set_mode(VoiceMode::Muted).await.unwrap();
    // No microphone is needed while muted: nothing is missing.
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::Ready
    );
}

/// A mute while the recognizer loads keeps the microphone closed: the
/// thread applies what came during the load before it opens it.
#[tokio::test]
async fn muted_while_the_recognizer_loads_the_microphone_is_never_opened() {
    let parts = FakeParts::new(Start::Works, Start::NoMicrophone);
    let release = parts.hold_load();
    let loading = Arc::clone(&parts.loading);
    let voice = Arc::new(VoiceServiceClient::new(Arc::new(parts)));
    let starting = {
        let voice = Arc::clone(&voice);
        tokio::spawn(async move { voice.start(&CoreSettings::default()).await })
    };
    fakes::loading_began(&loading).await;
    voice.set_mode(VoiceMode::Muted).await.unwrap();
    drop(release);
    // Opened, the missing microphone would be `no_device`.
    assert_eq!(starting.await.unwrap(), VoiceHealth::Ready);
}

#[tokio::test]
async fn a_lost_microphone_is_not_reported_over_a_voice_that_failed() {
    let parts = FakeParts::new(Start::Fails, Start::Works);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    let health = voice.start(&CoreSettings::default()).await;
    assert!(failed(&health, "not installed"), "{health:?}");
    next(&mut events).await; // voice.health failed

    // Another microphone, missing: the thread keeps quiet, `failed` stays.
    let settings = CoreSettings {
        input_device: Some("gone".to_owned()),
        ..CoreSettings::default()
    };
    voice.configure(&settings).await.unwrap();
    let heard = tokio::time::timeout(Duration::from_millis(300), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
}

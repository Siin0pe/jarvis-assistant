//! The settings' voices (JAR-171): `voice.list` gives the voice chain's
//! voices, and `voice.test` says a short sentence in a language under an id
//! of its own, never a turn's, with the voice cut too; it is refused while a
//! turn runs, which goes on. `settings.update` takes only a voice the
//! voice chain lists, installed, for its language.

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

use fakes::{FakeTools, says};
use jarvis_core::{EventBus, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink, outcomes};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Event, Lang, TurnStatus,
};
use support::{
    DrivenEngine, FakeCards, done, next, setup, setup_engine_with_cards, spoken_turn, until_ended,
    wake,
};

#[tokio::test]
async fn voice_list_gives_the_voice_chains_voices() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    let outcome = s.orchestrator.try_handle(Command::VoiceList).await.unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Voices {
            voices: outcomes::voices()
        }
    );
}

#[tokio::test]
async fn voice_test_speaks_under_its_own_id_and_cuts_nothing() {
    let mut s = setup(vec![says(&["Il fait beau."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = spoken_turn(&mut s, "Quel temps fait-il ?", Lang::Fr).await;
    let stops = s.voice.stops();

    let outcome = s
        .orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::En })
        .await
        .unwrap();

    assert_eq!(outcome, CommandOutcome::Accepted);
    let spoken = s.voice.spoken();
    let (test_id, text, lang) = spoken.last().unwrap();
    assert_eq!(
        (text.as_str(), *lang),
        ("Hello, I'm Jarvis. This is my voice.", Lang::En)
    );
    // Not the answer's id: its first word heard (ENF-01) is never this one.
    assert_ne!(*test_id, turn_id);
    // Ended, so the voice can say it and report `tts.ended`.
    assert_eq!(s.voice.ended().last(), Some(test_id));
    // Waits behind what the voice says: the end of the answer is not cut.
    assert_eq!(s.voice.stops(), stops);
    assert_eq!(s.orchestrator.session().turns.len(), 1);
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test]
async fn voice_test_is_said_with_the_voice_cut() {
    // The user asked to hear it: `voiceOutput` cuts the answers, not this.
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let outcome = s
        .orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::Fr })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    let spoken = s.voice.spoken();
    assert_eq!(spoken.len(), 1, "{spoken:?}");
    assert_eq!(spoken[0].1, "Bonjour, je suis Jarvis. Voici ma voix.");
    assert_eq!(spoken[0].2, Lang::Fr);
}

#[tokio::test]
async fn voice_test_a_voice_cannot_say_is_refused_with_its_reason() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.voice.refuse_speech();
    let outcome = s
        .orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::En })
        .await
        .unwrap();
    // The settings' language, never the voice's technical error.
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::VoiceUnavailable {
                reason: "Cette voix ne peut pas parler pour l'instant.".to_owned()
            }
        }
    );
    assert_eq!(s.voice.ended(), Vec::new());
}

#[tokio::test]
async fn voice_test_while_a_turn_runs_is_refused_and_the_turn_goes_on() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(DrivenEngine::default());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice.clone(),
        bus,
        true,
        sessions,
        Arc::new(FakeCards::default()),
    );
    let started = orchestrator
        .try_handle(Command::TurnSubmit {
            text: "Supprime a.txt.".to_owned(),
        })
        .await
        .unwrap();
    let CommandOutcome::TurnStarted { turn_id } = started else {
        panic!("{started:?}");
    };
    next(&mut events).await;

    let outcome = orchestrator
        .try_handle(Command::VoiceTest { lang: Lang::Fr })
        .await
        .unwrap();

    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: "Je n'ai pas fini de répondre.".to_owned()
            }
        }
    );
    assert_eq!(voice.spoken(), Vec::new());
    assert_eq!(voice.stops(), 0);
    engine.send(done(TurnStatus::Done));
    let ended = until_ended(&mut events, &turn_id).await.pop().unwrap();
    assert!(
        matches!(
            ended.event,
            Event::TurnEnded {
                status: TurnStatus::Done,
                ..
            }
        ),
        "{ended:?}"
    );
}

#[tokio::test]
async fn settings_take_only_an_installed_voice_of_its_language() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    let choose = |lang, id: &str| {
        let mut settings: CoreSettings = s.orchestrator.settings();
        settings.voices.insert(lang, id.to_owned());
        Command::SettingsUpdate {
            settings: Box::new(settings),
        }
    };
    let refused = |reason: &str| {
        Ok(CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: reason.to_owned(),
            },
        })
    };
    // In the mock's list but not downloaded; another language's; unknown.
    for (lang, id, reason) in [
        (
            Lang::Fr,
            "vits-coqui-fr-css10",
            "voice vits-coqui-fr-css10 is not downloaded",
        ),
        (
            Lang::Fr,
            "pocket-tts-en-azelma",
            "no voice pocket-tts-en-azelma for Fr",
        ),
        (Lang::En, "nope", "no voice nope for En"),
    ] {
        assert_eq!(
            s.orchestrator.try_handle(choose(lang, id)).await,
            refused(reason)
        );
    }
    assert!(s.orchestrator.settings().voices.is_empty());
    assert_eq!(
        s.orchestrator
            .try_handle(choose(Lang::Fr, "pocket-tts-fr-estelle"))
            .await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(
        s.orchestrator
            .settings()
            .voices
            .get(&Lang::Fr)
            .map(String::as_str),
        Some("pocket-tts-fr-estelle")
    );
}

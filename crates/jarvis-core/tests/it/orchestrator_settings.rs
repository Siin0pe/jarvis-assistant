//! The settings screens' commands: `settings.get`,
//! `settings.update`, `audio.devices` and `theme.select`, and the settings
//! following `voice.output` and `shortcut.set`.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::time;

use std::sync::Arc;

use async_trait::async_trait;
use fakes::FakeTools;
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    Appearance, AudioDevice, Command, CommandError, CommandOutcome, CoreSettings, Event, Lang,
    ListenState, NoticeLevel, PluginId, ShortcutAction, Theme, TurnId, VoiceError, VoiceEvent,
    VoiceLevels, VoiceLink, VoiceMode,
};
use support::{Setup, next, setup, setup_with, wake};
use time::after;
use tokio::sync::{Notify, mpsc, watch};

fn setup_quiet() -> Setup {
    setup(Vec::new(), FakeTools::new(&[]), true)
}

async fn update(s: &Setup, settings: CoreSettings) -> CommandOutcome {
    s.orchestrator
        .try_handle(Command::SettingsUpdate {
            settings: Box::new(settings),
        })
        .await
        .unwrap()
}

fn refused(reason: &str) -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::InvalidArgument {
            reason: reason.to_owned(),
        },
    }
}

#[tokio::test]
async fn settings_get_reads_the_settings_in_use() {
    let s = setup_quiet();
    let outcome = s
        .orchestrator
        .try_handle(Command::SettingsGet)
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Settings {
            settings: support::config(true).settings
        }
    );
}

#[tokio::test]
async fn an_update_applies_publishes_and_records_the_new_settings() {
    let mut s = setup_quiet();
    let asked = CoreSettings {
        language: Lang::En,
        thinking: true,
        input_device: Some("default".into()),
        ..s.orchestrator.settings()
    };
    assert_eq!(update(&s, asked.clone()).await, CommandOutcome::Accepted);

    let applied = CoreSettings {
        revision: 1,
        ..asked
    };
    assert_eq!(
        next(&mut s.events).await.event,
        Event::SettingsChanged {
            settings: applied.clone()
        }
    );
    assert_eq!(s.orchestrator.settings(), applied);
    assert_eq!(s.bus.language(), Lang::En);
    // The voice takes its settings (wake on the name, microphone, voices).
    assert_eq!(s.voice.settings(), Some(applied.clone()));
    // Recorded for the next start.
    assert_eq!(s.settings.settings(), Some(applied));
    assert!(s.events.try_recv().is_err(), "no notice: it was recorded");
}

#[tokio::test]
async fn an_update_on_an_old_revision_is_a_conflict_and_changes_nothing() {
    let mut s = setup_quiet();
    let read = s.orchestrator.settings();
    s.orchestrator.set_voice_output(false).await;
    while s.events.try_recv().is_ok() {}
    let outcome = update(
        &s,
        CoreSettings {
            thinking: true,
            ..read
        },
    )
    .await;
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::Conflict { current: 1 }
        }
    );
    assert!(!s.orchestrator.settings().thinking);
    assert!(s.events.try_recv().is_err(), "nothing published");
    assert_eq!(s.settings.settings(), None, "nothing recorded");
}

#[tokio::test]
async fn an_invalid_value_is_refused_before_any_effect() {
    let mut s = setup_quiet();
    let before = s.orchestrator.settings();
    let refusals = [
        (
            CoreSettings {
                idle_timeout_ms: jarvis_protocol::Millis::new(0),
                voice_output: false,
                ..before.clone()
            },
            "idleTimeoutMs cannot be 0",
        ),
        (
            CoreSettings {
                input_device: Some("unplugged".into()),
                ..before.clone()
            },
            "no microphone unplugged",
        ),
    ];
    for (settings, reason) in refusals {
        assert_eq!(update(&s, settings).await, refused(reason));
    }
    assert_eq!(s.orchestrator.settings(), before);
    assert!(s.events.try_recv().is_err(), "nothing published");
    assert_eq!(s.voice.settings(), None, "the voice was not told");
    assert_eq!(s.voice.stops(), 0, "the voice was not cut");
    assert_eq!(s.settings.saves(), 0, "nothing recorded");
}

#[tokio::test]
async fn the_shortcuts_change_only_through_shortcut_set() {
    let s = setup_quiet();
    let mut settings = s.orchestrator.settings();
    settings.shortcuts.wake = "Alt+KeyJ".into();
    assert_eq!(
        update(&s, settings).await,
        refused("the shortcuts change through shortcut.set")
    );

    // Keys the shell had accepted: the settings follow, and an update read
    // after keeps them.
    s.orchestrator
        .shortcut_changed(ShortcutAction::Wake, "Alt+KeyJ".into());
    let read = s.orchestrator.settings();
    assert_eq!(read.shortcuts.wake, "Alt+KeyJ");
    assert_eq!(read.revision, 1);
    let outcome = update(
        &s,
        CoreSettings {
            thinking: true,
            ..read
        },
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(s.orchestrator.settings().shortcuts.wake, "Alt+KeyJ");
}

#[tokio::test]
async fn turning_the_voice_off_by_an_update_cuts_it_at_once() {
    let mut s = setup_quiet();
    let settings = CoreSettings {
        voice_output: false,
        ..s.orchestrator.settings()
    };
    assert_eq!(update(&s, settings).await, CommandOutcome::Accepted);
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: false }
    );
    assert_eq!(s.voice.stops(), 1);
    assert!(!s.orchestrator.voice_output());
    assert!(!s.settings.voice_output());
}

#[tokio::test]
async fn settings_not_recorded_still_apply_and_say_so() {
    let mut s = setup_quiet();
    s.settings.fail_save(true);
    let settings = CoreSettings {
        thinking: true,
        ..s.orchestrator.settings()
    };
    assert_eq!(update(&s, settings).await, CommandOutcome::Accepted);
    assert!(s.orchestrator.settings().thinking);
    assert!(matches!(
        next(&mut s.events).await.event,
        Event::SettingsChanged { .. }
    ));
    let Event::Notice { notice } = next(&mut s.events).await.event else {
        panic!("no notice");
    };
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert!(!notice.spoken);
    assert!(notice.text.starts_with("Les réglages sont appliqués"));

    // The next change records both, once the disk is back.
    s.settings.fail_save(false);
    let settings = CoreSettings {
        idle_timeout_ms: jarvis_protocol::Millis::new(5_000),
        ..s.orchestrator.settings()
    };
    assert_eq!(update(&s, settings).await, CommandOutcome::Accepted);
    let recorded = s.settings.settings().unwrap();
    assert!(recorded.thinking);
    assert_eq!(
        recorded.idle_timeout_ms,
        jarvis_protocol::Millis::new(5_000)
    );
}

#[tokio::test(start_paused = true)]
async fn new_listening_timers_apply_from_the_next_wake() {
    let mut s = setup_quiet();
    let _listener = s.orchestrator.listen().unwrap();
    let settings = CoreSettings {
        // The shortest choice of the settings screen, inside a window
        // longer than it.
        auto_pause_ms: jarvis_protocol::Millis::new(10_000),
        idle_timeout_ms: jarvis_protocol::Millis::new(30_000),
        ..s.orchestrator.settings()
    };
    assert_eq!(update(&s, settings).await, CommandOutcome::Accepted);
    while s.events.try_recv().is_ok() {}
    wake(&s.orchestrator, &mut s.events).await;
    after(9_999).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    after(2).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
}

#[tokio::test]
async fn audio_devices_lists_the_voices_microphones() {
    let s = setup_quiet();
    let outcome = s
        .orchestrator
        .try_handle(Command::AudioDevices)
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::AudioDevices {
            devices: vec![AudioDevice {
                id: "default".into(),
                name: "Microphone".into(),
                is_default: true,
                processed: false,
            }]
        }
    );
}

#[tokio::test]
async fn the_light_theme_is_published_and_recorded() {
    let mut s = setup_quiet();
    let light = Theme {
        plugin_id: None,
        appearance: Appearance::Light,
    };
    let outcome = s
        .orchestrator
        .try_handle(Command::ThemeSelect {
            theme: light.clone(),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ThemeChanged {
            theme: light.clone()
        }
    );
    assert_eq!(s.settings.theme(), Some(light));
}

#[tokio::test]
async fn a_plugins_theme_is_refused_while_no_plugin_runs() {
    let mut s = setup_quiet();
    let mail = PluginId::new("jarvis.mail");
    let outcome = s
        .orchestrator
        .try_handle(Command::ThemeSelect {
            theme: Theme {
                plugin_id: Some(mail.clone()),
                appearance: Appearance::Dark,
            },
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::UnknownPlugin { plugin_id: mail }
        }
    );
    assert!(s.events.try_recv().is_err(), "nothing published");
    assert_eq!(s.settings.theme(), None, "nothing recorded");
}

/// The mock voice, whose microphone list waits until the test releases it:
/// an update is held between its checks and its effects.
#[derive(Default)]
struct HeldDevices {
    voice: MockVoiceLink,
    asked: Notify,
    release: Notify,
}

#[async_trait]
impl VoiceLink for HeldDevices {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.voice.speak(text, turn_id, lang).await
    }
    async fn end_turn(&self, turn_id: TurnId) {
        self.voice.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        self.voice.stop().await;
    }
    async fn stop_turn(&self, turn_id: TurnId) {
        self.voice.stop_turn(turn_id).await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.voice.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.voice.set_listen_state(state).await;
    }
    async fn push_to_talk(&self, pressed: bool, press: u32) {
        self.voice.push_to_talk(pressed, press).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.voice.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.asked.notify_one();
        self.release.notified().await;
        self.voice.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.voice.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.voice.report_levels(enabled).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.voice.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.voice.take_events()
    }
}

#[tokio::test]
async fn a_change_during_the_checks_makes_the_update_a_conflict() {
    let voice = Arc::new(HeldDevices::default());
    let s = setup_with(Vec::new(), FakeTools::new(&[]), true, Arc::clone(&voice));
    let settings = CoreSettings {
        input_device: Some("default".into()),
        thinking: true,
        push_to_talk: true,
        ..s.orchestrator.settings()
    };
    let update = tokio::spawn({
        let orchestrator = Arc::clone(&s.orchestrator);
        async move {
            orchestrator
                .try_handle(Command::SettingsUpdate {
                    settings: Box::new(settings),
                })
                .await
        }
    });
    // Held on the microphone check: the voice is cut meanwhile.
    voice.asked.notified().await;
    s.orchestrator.set_voice_output(false).await;
    voice.release.notify_one();

    assert_eq!(
        update.await.unwrap().unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::Conflict { current: 1 }
        }
    );
    // The cut stands; the update checked against older settings applied
    // nothing.
    let in_use = s.orchestrator.settings();
    assert!(!in_use.voice_output);
    assert!(!in_use.thinking);
    // Told the new mode first, the voice is back in the one in force.
    assert_eq!(voice.voice.mode(), VoiceMode::Listen);
}

#[tokio::test]
async fn the_same_voice_output_again_changes_no_revision() {
    let s = setup_quiet();
    s.orchestrator.set_voice_output(true).await;
    assert_eq!(s.orchestrator.settings().revision, 0);
}

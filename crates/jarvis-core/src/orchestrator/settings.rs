//! The settings of Jarvis while it runs: `settings.get` reads
//! them, `settings.update` and `voice.output` (EF-14) change them, and each
//! change is recorded through the
//! [`SettingsStore`](jarvis_protocol::SettingsStore) port so that the next
//! start reads it back. `settings.changed` follows every change.

use std::convert::Infallible;
use std::sync::Arc;

use jarvis_protocol::{
    CommandError, CommandOutcome, CoreSettings, Event, Lang, NoticeLevel, SettingsStore,
    ShortcutAction, StoreError,
};

use super::Orchestrator;
use crate::events::Delivery;
use crate::listen::ListenTimeouts;

impl Orchestrator {
    /// The settings in use (`settings.get`).
    #[must_use]
    pub fn settings(&self) -> CoreSettings {
        self.shared.lock().config.settings.clone()
    }

    /// Replaces the settings (`settings.update`), then records the keys
    /// that changed in `config.toml`.
    ///
    /// Everything is checked before anything applies: the revision the
    /// client read (`conflict` when another change came first), each value
    /// ([`CoreSettings::check`]), the shortcuts' keys, which only
    /// `shortcut.set` changes since the system must accept them first, and
    /// a new microphone, which must be one the voice lists. A voice that refuses
    /// the microphone's mode refuses the change of `pushToTalk`. Then the
    /// settings apply at once: the answers' language and the thinking mode
    /// from the next turn, the listening timers from the next window, the
    /// voice off at once (as `voice.output`), and the voice's own settings
    /// through its port. They stand whatever happens to the file: a failed
    /// record is logged and shown as a notice.
    pub async fn update_settings(&self, settings: CoreSettings) -> CommandOutcome {
        let current = self.settings();
        if let Err(error) = self.check_update(&current, &settings).await {
            return CommandOutcome::Rejected { error };
        }
        // Another change may have come during the checks (a `voice.output`,
        // a shortcut, another update): this one was checked against older
        // settings. No lock waits for them, so a slow record never delays
        // the next change (§6.1: a voice cut stops within 100 ms).
        let push_to_talk = settings.push_to_talk;
        let change = || {
            self.change_settings(|in_use| {
                if in_use.revision != current.revision {
                    return Err(CommandError::Conflict {
                        current: in_use.revision,
                    });
                }
                *in_use = CoreSettings {
                    revision: in_use.revision,
                    ..settings
                };
                if in_use.voice_output != current.voice_output {
                    self.bus.publish(
                        None,
                        Event::VoiceOutput {
                            enabled: in_use.voice_output,
                        },
                    );
                }
                Ok(true)
            })
        };
        let applied = if push_to_talk == current.push_to_talk {
            change()
        } else {
            self.change_push_to_talk(push_to_talk, change).await
        };
        let applied = match applied {
            Ok(Some(applied)) => applied,
            // Never: an update always reports a change.
            Ok(None) => return CommandOutcome::Accepted,
            Err(error) => return CommandOutcome::Rejected { error },
        };
        // A later change may have turned the voice back on since this one:
        // the value in force decides, never the one this change carried.
        if current.voice_output && !self.voice_output() {
            self.cut_voice().await;
        }
        let configure = async {
            // The settings in use now, not `applied`: a later change may
            // have come meanwhile, and the voice must end on it.
            if let Err(err) = self.voice.configure(&self.settings()).await {
                tracing::warn!(error = %err, "the voice did not take the new settings");
                self.bus.notify(
                    NoticeLevel::Warning,
                    voice_refused(applied.language),
                    Delivery::Shown,
                );
            }
        };
        tokio::join!(configure, self.record_settings());
        CommandOutcome::Accepted
    }

    /// Applies `change` to the settings in use, under their lock: when it
    /// reports a change, the revision goes up by one, the listening delays
    /// and the memory switch follow the settings now in force, and
    /// `settings.changed` goes out under the same lock, so clients get the
    /// changes in revision order. Returns the new settings, `None` when
    /// nothing changed.
    pub(super) fn change_settings<E>(
        &self,
        change: impl FnOnce(&mut CoreSettings) -> Result<bool, E>,
    ) -> Result<Option<CoreSettings>, E> {
        let mut shared = self.shared.lock();
        let in_use = &mut shared.config.settings;
        if !change(in_use)? {
            return Ok(None);
        }
        in_use.revision = in_use.revision.wrapping_add(1);
        // What the settings now in force imply, under the same lock as the
        // change: a later change applies its own effects after this one, so
        // an older change never overwrites them.
        self.listen.set_timeouts(ListenTimeouts::from(&*in_use));
        self.memory.set_enabled(in_use.memory);
        let settings = in_use.clone();
        self.bus.publish(
            None,
            Event::SettingsChanged {
                settings: settings.clone(),
            },
        );
        Ok(Some(settings))
    }

    /// The checks of [`update_settings`](Self::update_settings), against
    /// the settings in use.
    async fn check_update(
        &self,
        current: &CoreSettings,
        settings: &CoreSettings,
    ) -> Result<(), CommandError> {
        if settings.revision != current.revision {
            return Err(CommandError::Conflict {
                current: current.revision,
            });
        }
        if settings.recognition_model != current.recognition_model && self.moving() {
            return Err(crate::models_move::moving_error());
        }
        settings
            .check()
            .map_err(|err| CommandError::InvalidArgument {
                reason: err.to_string(),
            })?;
        if settings.shortcuts != current.shortcuts {
            return Err(CommandError::InvalidArgument {
                reason: "the shortcuts change through shortcut.set".to_owned(),
            });
        }
        if settings.input_device != current.input_device
            && let Some(device) = &settings.input_device
            && !self
                .voice
                .input_devices()
                .await
                .iter()
                .any(|known| &known.id == device)
        {
            return Err(CommandError::InvalidArgument {
                reason: format!("no microphone {device}"),
            });
        }
        if settings.voices != current.voices {
            self.check_voices(&current.voices, &settings.voices).await?;
        }
        Ok(())
    }

    /// The keys of `action` changed (`shortcut.set`, recorded by the
    /// shell): the settings follow, so that `settings.get` reads them and a
    /// `settings.update` keeps them.
    pub fn shortcut_changed(&self, action: ShortcutAction, keys: String) {
        let Ok(_) = self.change_settings(|in_use| {
            let changed = in_use.shortcuts.keys(action) != keys;
            in_use.shortcuts.set(action, keys);
            Ok::<_, Infallible>(changed)
        });
    }

    /// Waits for the records spoken commands started (the end of Jarvis).
    pub async fn flush_settings(&self) {
        self.records.close();
        self.records.wait().await;
        self.records.reopen();
    }

    /// Records the settings in use: the store writes the keys that differ
    /// from what the file holds, so a failed record is written by the next
    /// change. One record at a time, as the voice output's.
    pub(super) async fn record_settings(&self) {
        let _one_at_a_time = self.settings_write.lock().await;
        let settings = self.settings();
        let language = settings.language;
        if let Err(failure) = self.save(move |store| store.save_settings(&settings)).await {
            tracing::error!(error = %failure, "cannot record the settings");
            self.bus.notify(
                NoticeLevel::Warning,
                settings_not_recorded(language),
                Delivery::Shown,
            );
        }
    }

    /// [`save`], on this orchestrator's store.
    pub(super) async fn save(
        &self,
        record: impl FnOnce(&dyn SettingsStore) -> Result<(), StoreError> + Send + 'static,
    ) -> Result<(), String> {
        save(Arc::clone(&self.settings), record).await
    }
}

/// Runs `record` on `store` off the async threads (blocking file I/O); the
/// failure, of the record or of its task, as text.
pub(super) async fn save(
    store: Arc<dyn SettingsStore>,
    record: impl FnOnce(&dyn SettingsStore) -> Result<(), StoreError> + Send + 'static,
) -> Result<(), String> {
    match tokio::task::spawn_blocking(move || record(store.as_ref())).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(err.to_string()),
    }
}

/// The notice of voice settings the voice did not take (a voice it cannot
/// load): the other settings apply.
fn voice_refused(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Les réglages sont appliqués, sauf ceux de la voix.".to_owned(),
        Lang::En => "The settings apply, except the voice's.".to_owned(),
    }
}

/// The notice of settings that apply now but will not survive a restart.
fn settings_not_recorded(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Les réglages sont appliqués, mais je n'ai pas pu les enregistrer : ils \
                     seront perdus au prochain démarrage."
            .to_owned(),
        Lang::En => "The settings apply, but I could not save them: they will be lost at the \
                     next start."
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use async_trait::async_trait;
    use jarvis_protocol::mock::{
        MockEngine, MockMemoryStore, MockSessionStore, MockSettingsStore, MockVoiceLink,
    };
    use jarvis_protocol::{
        ListenState, ModelProfile, ModelProfileId, PermissionRequest, PlanId, ProfileOrigin,
        TurnId, UserDecision,
    };

    use super::*;
    use crate::WakeSource;
    use crate::clock::Clock;
    use crate::events::EventBus;
    use crate::memory::Memory;
    use crate::orchestrator::{
        AddedProfile, Cards, OrchestratorConfig, OrchestratorPorts, Profiles, SpokenAnswer,
    };
    use crate::sessions::SessionManager;

    /// The active profile of these tests.
    fn profile() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("standard"),
            origin: ProfileOrigin::Manual,
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.to_owned(),
            model: "model.gguf".to_owned(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        }
    }

    /// One active profile, which never switches.
    struct OneProfile;

    #[async_trait]
    impl Profiles for OneProfile {
        fn active(&self) -> ModelProfile {
            profile()
        }

        fn all(&self) -> Vec<ModelProfile> {
            vec![profile()]
        }

        async fn add(&self, path: &str) -> Result<AddedProfile, CommandError> {
            Ok(AddedProfile {
                profile: ModelProfile::custom(path),
                exceeds_card: false,
            })
        }

        fn switch_running(&self) -> tokio::sync::watch::Receiver<bool> {
            tokio::sync::watch::channel(false).1
        }

        async fn select(&self, _profile: &ModelProfileId) -> Result<(), CommandError> {
            Ok(())
        }
    }

    /// No validation card.
    struct NoCards;

    impl Cards for NoCards {
        fn decide_open(
            &self,
            _turn_id: &TurnId,
            _decision: UserDecision,
            _heard: &[PlanId],
        ) -> SpokenAnswer {
            SpokenAnswer::NoCard
        }

        fn confirm_step(&self, _: &TurnId, _: crate::StepVerb, _: &[PlanId]) -> SpokenAnswer {
            SpokenAnswer::NoCard
        }

        fn pending(&self) -> Vec<PermissionRequest> {
            Vec::new()
        }

        fn close_turn(&self, _turn_id: &TurnId) {}
    }

    /// A clock stopped at one instant.
    #[derive(Debug)]
    struct FixedClock;

    impl Clock for FixedClock {
        fn now(&self) -> jarvis_protocol::Timestamp {
            jarvis_protocol::Timestamp::new(1_796_373_000_000)
        }
    }

    /// An orchestrator over the protocol's mocks.
    fn orchestrator() -> Arc<Orchestrator> {
        Arc::new(Orchestrator::new(
            OrchestratorPorts {
                engine: Arc::new(MockEngine::answering("ok", Duration::ZERO)),
                voice: Arc::new(MockVoiceLink::default()),
                profiles: Arc::new(OneProfile),
                cards: Arc::new(NoCards),
                settings: Arc::new(MockSettingsStore::new(true)),
                sessions: Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
                memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
                clock: Arc::new(FixedClock),
            },
            EventBus::new(),
            OrchestratorConfig {
                settings: CoreSettings::default(),
                time_zone: "Europe/Paris".to_owned(),
                os: "freebsd".to_owned(),
            },
        ))
    }

    /// `ms` later on tokio's paused clock, its tasks run.
    async fn after(ms: u64) {
        tokio::time::advance(Duration::from_millis(ms)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    /// The listening delays follow the settings in force, applied
    /// under the settings' lock with the change itself. Installed after the
    /// lock was released, they could overwrite those of a change applied
    /// meanwhile, and a longer automatic pause would stay in force than the
    /// one shown (ADR-0055).
    #[tokio::test(start_paused = true)]
    async fn a_settings_change_installs_the_listening_timeouts_in_force() {
        let orchestrator = orchestrator();
        let applied = orchestrator
            .change_settings(|in_use| {
                in_use.idle_timeout_ms = jarvis_protocol::Millis::new(1_000);
                Ok::<_, CommandError>(true)
            })
            .unwrap();
        assert!(applied.is_some());

        assert_eq!(
            orchestrator.listen.wake(WakeSource::Shortcut).await,
            ListenState::Active
        );
        after(999).await;
        assert!(orchestrator.listen.hears_requests());
        after(2).await;
        assert!(
            !orchestrator.listen.hears_requests(),
            "the window kept the 8 s default: the change's delays were not installed"
        );
    }

    #[tokio::test]
    async fn a_settings_update_publishes_the_new_language_on_the_bus() {
        let orchestrator = orchestrator();
        let settings = CoreSettings {
            language: Lang::En,
            ..orchestrator.settings()
        };
        assert_eq!(
            orchestrator.update_settings(settings).await,
            CommandOutcome::Accepted
        );
        assert_eq!(orchestrator.bus.language(), Lang::En);
    }

    #[test]
    fn the_voice_settings_refused_are_said_in_one_short_sentence() {
        let fr = voice_refused(Lang::Fr);
        assert_eq!(fr, "Les réglages sont appliqués, sauf ceux de la voix.");
        assert_eq!(
            voice_refused(Lang::En),
            "The settings apply, except the voice's."
        );
    }
}

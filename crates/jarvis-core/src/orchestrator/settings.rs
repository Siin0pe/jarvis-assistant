//! The settings of Jarvis while it runs (JAR-149): `settings.get` reads
//! them, `settings.update` and `voice.output` (EF-14) change them, and each
//! change is recorded through the
//! [`SettingsStore`](jarvis_protocol::SettingsStore) port so that the next
//! start reads it back. `settings.changed` follows every change.

use std::sync::Arc;

use jarvis_protocol::{
    CommandError, CommandOutcome, CoreSettings, Event, Lang, NoticeLevel, ShortcutAction,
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
    /// a new microphone, which must be one the voice lists. Then the
    /// settings apply at once: the answers' language and the thinking mode
    /// from the next turn, the listening timers from the next window, the
    /// voice off at once (as `voice.output`), and the voice's own settings
    /// through its port. They stand whatever happens to the file: a failed
    /// record is logged and shown as a notice.
    pub async fn update_settings(&self, settings: CoreSettings) -> CommandOutcome {
        let _one_at_a_time = self.settings_change.lock().await;
        let current = self.settings();
        if let Err(error) = self.check_update(&current, &settings).await {
            return CommandOutcome::Rejected { error };
        }
        let applied = {
            let mut shared = self.shared.lock();
            let in_use = &mut shared.config.settings;
            // `voice.output` or a shortcut may have changed them meanwhile:
            // they do not wait for an update.
            if in_use.revision != current.revision {
                return CommandOutcome::Rejected {
                    error: CommandError::Conflict {
                        current: in_use.revision,
                    },
                };
            }
            *in_use = CoreSettings {
                revision: current.revision.wrapping_add(1),
                ..settings
            };
            in_use.clone()
        };
        self.listen.set_timeouts(ListenTimeouts::from(&applied));
        if applied.voice_output != current.voice_output {
            self.bus.publish(
                None,
                Event::VoiceOutput {
                    enabled: applied.voice_output,
                },
            );
            if !applied.voice_output {
                self.voice.stop().await;
            }
        }
        if let Err(err) = self.voice.configure(&applied).await {
            tracing::warn!(error = %err, "the voice did not take the new settings");
        }
        self.bus
            .publish(None, Event::SettingsChanged { settings: applied });
        self.record_settings().await;
        CommandOutcome::Accepted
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
        Ok(())
    }

    /// The keys of `action` changed (`shortcut.set`, recorded by the
    /// shell): the settings follow, so that `settings.get` reads them and a
    /// `settings.update` keeps them.
    pub fn shortcut_changed(&self, action: ShortcutAction, keys: String) {
        let settings = {
            let mut shared = self.shared.lock();
            let in_use = &mut shared.config.settings;
            in_use.shortcuts.set(action, keys);
            in_use.revision = in_use.revision.wrapping_add(1);
            in_use.clone()
        };
        self.bus.publish(None, Event::SettingsChanged { settings });
    }

    /// Turns the spoken answers on or off (`voice.output`, EF-14), and
    /// records the choice in `config.toml` for the next start.
    ///
    /// Off, the voice stops at once, the sentence being spoken included, and
    /// the rest of the answer is only shown. Back on, only the sentences that
    /// come next are spoken: past answers are never read again.
    ///
    /// The change applies before it is recorded, so a slow disk never delays
    /// it (§6.1: speech stops within 100 ms). It stands whatever happens to
    /// the file: a failed record is logged and shown as a notice.
    pub async fn set_voice_output(&self, enabled: bool) {
        let settings = {
            let mut shared = self.shared.lock();
            let in_use = &mut shared.config.settings;
            in_use.voice_output = enabled;
            in_use.revision = in_use.revision.wrapping_add(1);
            in_use.clone()
        };
        self.bus.publish(None, Event::VoiceOutput { enabled });
        if !enabled {
            self.voice.stop().await;
        }
        self.bus.publish(None, Event::SettingsChanged { settings });
        self.record_voice_output().await;
    }

    /// Records the voice output in use. One record at a time, each saving
    /// the value in use when it starts: whatever order the changes came in,
    /// the last record saves the last value, and the file never ends on an
    /// older one.
    async fn record_voice_output(&self) {
        let mut recorded = self.settings_write.lock().await;
        let (enabled, language) = {
            let shared = self.shared.lock();
            let in_use = &shared.config.settings;
            (in_use.voice_output, in_use.language)
        };
        let store = Arc::clone(&self.settings);
        let saved = tokio::task::spawn_blocking(move || store.save_voice_output(enabled)).await;
        match saved {
            Ok(Ok(())) => recorded.voice_output = enabled,
            Ok(Err(err)) => self.not_recorded(&err.to_string(), language, enabled),
            Err(err) => self.not_recorded(&err.to_string(), language, enabled),
        }
    }

    /// Records the settings in use, as the keys that differ from what the
    /// file holds; one record at a time, as
    /// [`record_voice_output`](Self::record_voice_output). A failed record
    /// is tried again by the next change: the copy of the file stays as it
    /// was.
    async fn record_settings(&self) {
        let mut recorded = self.settings_write.lock().await;
        let settings = self.settings();
        let store = Arc::clone(&self.settings);
        let (before, after) = (recorded.clone(), settings.clone());
        let saved = tokio::task::spawn_blocking(move || store.save_settings(&before, &after)).await;
        let failure = match saved {
            Ok(Ok(())) => {
                *recorded = settings;
                return;
            }
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::error!(error = %failure, "cannot record the settings");
        self.bus.notify(
            NoticeLevel::Warning,
            settings_not_recorded(settings.language),
            Delivery::Shown,
        );
    }

    /// Logs and shows a voice output that will not survive a restart; never
    /// said aloud once the voice is cut.
    fn not_recorded(&self, failure: &str, language: Lang, enabled: bool) {
        tracing::error!(enabled, error = %failure, "cannot record the voice output");
        self.bus.notify(
            NoticeLevel::Warning,
            voice_not_recorded(language, enabled),
            Delivery::as_answers(enabled),
        );
    }

    /// Whether the answers are spoken (EF-14).
    #[must_use]
    pub fn voice_output(&self) -> bool {
        self.shared.lock().config.settings.voice_output
    }
}

/// The notice of a voice choice that will not survive a restart, in the
/// answers' language.
fn voice_not_recorded(lang: Lang, enabled: bool) -> String {
    match (lang, enabled) {
        (Lang::Fr, true) => {
            "Ma voix est rallumée, mais je n'ai pas pu enregistrer ce choix.".to_owned()
        }
        (Lang::Fr, false) => {
            "Ma voix est coupée, mais je n'ai pas pu enregistrer ce choix.".to_owned()
        }
        (Lang::En, true) => "My voice is back on, but I could not save this choice.".to_owned(),
        (Lang::En, false) => "My voice is off, but I could not save this choice.".to_owned(),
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

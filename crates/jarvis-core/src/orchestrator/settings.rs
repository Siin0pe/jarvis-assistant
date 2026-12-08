//! The settings of Jarvis while it runs (JAR-149): `settings.get` reads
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
use parking_lot::Mutex;
use tokio::task::JoinHandle;

use super::Orchestrator;
use super::state::Shared;
use crate::events::{Delivery, EventBus};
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
        let current = self.settings();
        if let Err(error) = self.check_update(&current, &settings).await {
            return CommandOutcome::Rejected { error };
        }
        // Another change may have come during the checks (a `voice.output`,
        // a shortcut, another update): this one was checked against older
        // settings. No lock waits for them, so a slow record never delays
        // the next change (§6.1: a voice cut stops within 100 ms).
        let applied = self.change_settings(|in_use| {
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
        });
        let applied = match applied {
            Ok(Some(applied)) => applied,
            // Never: an update always reports a change.
            Ok(None) => return CommandOutcome::Accepted,
            Err(error) => return CommandOutcome::Rejected { error },
        };
        self.listen.set_timeouts(ListenTimeouts::from(&applied));
        // The settings in use now: a later change may have come meanwhile.
        self.memory.set_enabled(self.settings().memory);
        if current.voice_output && !applied.voice_output {
            self.voice.stop().await;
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
    /// reports a change, the revision goes up by one and `settings.changed`
    /// goes out under the same lock, so clients get the changes in revision
    /// order. Returns the new settings, `None` when nothing changed.
    fn change_settings<E>(
        &self,
        change: impl FnOnce(&mut CoreSettings) -> Result<bool, E>,
    ) -> Result<Option<CoreSettings>, E> {
        let mut shared = self.shared.lock();
        let in_use = &mut shared.config.settings;
        if !change(in_use)? {
            return Ok(None);
        }
        in_use.revision = in_use.revision.wrapping_add(1);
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
        self.apply_voice_output(enabled).await;
        self.record_voice_output().await;
    }

    /// The part of [`set_voice_output`](Self::set_voice_output) that takes
    /// effect at once, without the disk: the caller records after it
    /// ([`record_voice_output_apart`](Self::record_voice_output_apart)).
    pub(super) async fn apply_voice_output(&self, enabled: bool) {
        let Ok(_) = self.change_settings(|in_use| {
            self.bus.publish(None, Event::VoiceOutput { enabled });
            // The same value again changes no setting: no new revision,
            // which would refuse a settings screen's next save.
            let changed = in_use.voice_output != enabled;
            in_use.voice_output = enabled;
            Ok::<_, Infallible>(changed)
        });
        if !enabled {
            self.voice.stop().await;
        }
    }

    /// Records the voice output in use ([`VoiceRecord::run`]) and waits.
    async fn record_voice_output(&self) {
        self.voice_record().run().await;
    }

    /// The same in a task of its own, for a spoken command: the voice's
    /// events are handled one at a time, and « stop » must not wait for the
    /// disk. The task follows the one before it, and
    /// [`flush_settings`](Self::flush_settings) waits for the last.
    pub(super) fn record_voice_output_apart(&self) {
        let record = self.voice_record();
        let mut last = self.records.lock();
        let before = last.take();
        *last = Some(tokio::spawn(async move {
            joined(before).await;
            record.run().await;
        }));
    }

    /// Waits for the records spoken commands started (the end of Jarvis).
    pub async fn flush_settings(&self) {
        let last = self.records.lock().take();
        joined(last).await;
    }

    fn voice_record(&self) -> VoiceRecord {
        VoiceRecord {
            one_at_a_time: Arc::clone(&self.settings_write),
            shared: Arc::clone(&self.shared),
            store: Arc::clone(&self.settings),
            bus: self.bus.clone(),
        }
    }

    /// Records the settings in use: the store writes the keys that differ
    /// from what the file holds, so a failed record is written by the next
    /// change. One record at a time, as the voice output's.
    async fn record_settings(&self) {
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

    /// Whether the answers are spoken (EF-14).
    #[must_use]
    pub fn voice_output(&self) -> bool {
        self.shared.lock().config.settings.voice_output
    }
}

/// What one record of the voice output needs, apart from the orchestrator,
/// so it can run in a task.
struct VoiceRecord {
    one_at_a_time: Arc<tokio::sync::Mutex<()>>,
    shared: Arc<Mutex<Shared>>,
    store: Arc<dyn SettingsStore>,
    bus: EventBus,
}

impl VoiceRecord {
    /// One record at a time, each saving the value in use when it starts:
    /// whatever order the changes came in, the last record saves the last
    /// value, and the file never ends on an older one.
    async fn run(self) {
        let _one_at_a_time = self.one_at_a_time.lock().await;
        let (enabled, language) = {
            let shared = self.shared.lock();
            let in_use = &shared.config.settings;
            (in_use.voice_output, in_use.language)
        };
        if let Err(failure) = save(self.store, move |store| store.save_voice_output(enabled)).await
        {
            tracing::error!(enabled, error = %failure, "cannot record the voice output");
            // Never said aloud once the voice is cut.
            self.bus.notify(
                NoticeLevel::Warning,
                voice_not_recorded(language, enabled),
                Delivery::as_answers(enabled),
            );
        }
    }
}

/// Runs `record` on `store` off the async threads (blocking file I/O); the
/// failure, of the record or of its task, as text.
async fn save(
    store: Arc<dyn SettingsStore>,
    record: impl FnOnce(&dyn SettingsStore) -> Result<(), StoreError> + Send + 'static,
) -> Result<(), String> {
    match tokio::task::spawn_blocking(move || record(store.as_ref())).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(err.to_string()),
    }
}

/// Waits for a record's task; a panic in it is logged.
async fn joined(task: Option<JoinHandle<()>>) {
    if let Some(task) = task
        && let Err(err) = task.await
    {
        tracing::error!(error = %err, "a record of the settings panicked");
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

/// The notice of voice settings the voice did not take (a voice it cannot
/// load): the other settings apply.
fn voice_refused(lang: Lang) -> String {
    match lang {
        Lang::Fr => {
            "Les réglages sont appliqués, mais la voix n'a pas pu prendre les siens.".to_owned()
        }
        Lang::En => "The settings apply, but the voice could not take its own.".to_owned(),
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

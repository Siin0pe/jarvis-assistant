//! The spoken answers on or off (`voice.output`, EF-14, ADR-0026): applied at
//! once, then recorded for the next start.

use std::convert::Infallible;
use std::sync::Arc;

use jarvis_protocol::{Event, Lang, NoticeLevel};

use super::Orchestrator;
use super::settings::save;
use crate::events::Delivery;

impl Orchestrator {
    /// Whether the answers are spoken (EF-14).
    #[must_use]
    pub fn voice_output(&self) -> bool {
        self.shared.lock().config.settings.voice_output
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
        self.voice_record().await;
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
        // A later change may have turned the voice back on since this one:
        // the value in force decides, never the one this change asked for.
        if !enabled && !self.voice_output() {
            self.voice.stop().await;
        }
    }

    /// The record of the voice output in use, a future that owns what it
    /// needs: awaited by `voice.output`, spawned for a spoken command. One
    /// record at a time, each saving the value in use when it starts:
    /// whatever order the changes came in, the last record saves the last
    /// value, and the file never ends on an older one.
    fn voice_record(&self) -> impl Future<Output = ()> + Send + 'static {
        let one_at_a_time = Arc::clone(&self.settings_write);
        let shared = Arc::clone(&self.shared);
        let store = Arc::clone(&self.settings);
        let bus = self.bus.clone();
        async move {
            let _one_at_a_time = one_at_a_time.lock().await;
            let (enabled, language) = {
                let shared = shared.lock();
                let in_use = &shared.config.settings;
                (in_use.voice_output, in_use.language)
            };
            if let Err(failure) = save(store, move |store| store.save_voice_output(enabled)).await {
                tracing::error!(enabled, error = %failure, "cannot record the voice output");
                // Never said aloud once the voice is cut.
                bus.notify(
                    NoticeLevel::Warning,
                    voice_not_recorded(language, enabled),
                    Delivery::as_answers(enabled),
                );
            }
        }
    }

    /// Records the voice output in a task of its own, for a spoken command:
    /// the voice's events are handled one at a time, and « stop » must not
    /// wait for the disk. Tracked, so that
    /// [`flush_settings`](Self::flush_settings) waits for it. One task per
    /// command said, so their number follows the pace of speech.
    pub(super) fn record_voice_output_apart(&self) {
        self.records.spawn(self.voice_record());
    }
}

/// The notice of a voice choice that will not survive a restart, in the
/// answers' language.
fn voice_not_recorded(lang: Lang, enabled: bool) -> String {
    match (lang, enabled) {
        (Lang::Fr, true) => {
            "Ma voix est rallumée, mais elle sera coupée au prochain démarrage.".to_owned()
        }
        (Lang::Fr, false) => {
            "Ma voix est coupée, mais elle reviendra au prochain démarrage.".to_owned()
        }
        (Lang::En, true) => "My voice is back on, but it will be off at the next start.".to_owned(),
        (Lang::En, false) => "My voice is off, but it will be back at the next start.".to_owned(),
    }
}

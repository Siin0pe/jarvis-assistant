//! The settings a command changes while Jarvis runs, recorded through the
//! [`SettingsStore`](jarvis_protocol::SettingsStore) port so that the next
//! start reads them back: `voice.output` (EF-14).

use std::sync::Arc;

use jarvis_protocol::{Event, Lang, Notice, NoticeId, NoticeLevel};
use uuid::Uuid;

use super::Orchestrator;

impl Orchestrator {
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
        self.shared.lock().config.voice_output = enabled;
        self.bus.publish(None, Event::VoiceOutput { enabled });
        if !enabled {
            self.voice.stop().await;
        }
        self.record_voice_output().await;
    }

    /// Records the voice output in use. One record at a time, each saving
    /// the value in use when it starts: whatever order the changes came in,
    /// the last record saves the last value, and the file never ends on an
    /// older one.
    async fn record_voice_output(&self) {
        let _one_at_a_time = self.settings_write.lock().await;
        let (enabled, language) = {
            let shared = self.shared.lock();
            (shared.config.voice_output, shared.config.language)
        };
        let store = Arc::clone(&self.settings);
        let recorded = tokio::task::spawn_blocking(move || store.save_voice_output(enabled)).await;
        let failure = match recorded {
            Ok(Ok(())) => return,
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::error!(enabled, error = %failure, "cannot record the voice output");
        let notice = Notice {
            id: NoticeId::new(Uuid::now_v7().to_string()),
            plugin_id: None,
            level: NoticeLevel::Warning,
            text: not_recorded(language, enabled),
            // Never said aloud once the voice is cut.
            spoken: enabled,
            actions: Vec::new(),
        };
        self.bus.publish(None, Event::Notice { notice });
    }

    /// Whether the answers are spoken (EF-14).
    #[must_use]
    pub fn voice_output(&self) -> bool {
        self.shared.lock().config.voice_output
    }
}

/// The notice of a choice that will not survive a restart, in the answers'
/// language.
fn not_recorded(lang: Lang, enabled: bool) -> String {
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

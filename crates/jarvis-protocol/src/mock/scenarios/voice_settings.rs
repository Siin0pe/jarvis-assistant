//! The voice settings changing, as the core publishes them (JAR-151): each
//! accepted `settings.update` gives a `settings.changed` at the next
//! revision, and `voice.output` its own event.

use crate::event::{Event, EventEnvelope};
use crate::settings::CoreSettings;

use super::script::Script;

/// The revision `mock::outcomes::settings_get` reads the settings at.
const READ_REVISION: u32 = 4;

/// The user moves the wake word's sensitivity from 50 to 70 a step at a
/// time, turns waking on the name off, then on again, then cuts the voice
/// and gives it back.
#[must_use]
pub fn voice_settings() -> Vec<EventEnvelope> {
    let mut settings = CoreSettings {
        revision: READ_REVISION,
        ..CoreSettings::default()
    };
    let mut changed = move |change: &dyn Fn(&mut CoreSettings)| {
        change(&mut settings);
        settings.revision += 1;
        Event::SettingsChanged {
            settings: settings.clone(),
        }
    };
    let mut script = Script::new(None).after(0, Event::VoiceOutput { enabled: true });
    for (index, threshold) in (55..=70).step_by(5).enumerate() {
        let wait = if index == 0 { 800 } else { 200 };
        script = script.after(wait, changed(&|s| s.wake_threshold = threshold));
    }
    script
        .after(1_000, changed(&|s| s.wake_word = false))
        .after(1_200, changed(&|s| s.wake_word = true))
        .after(1_000, Event::VoiceOutput { enabled: false })
        .after(0, changed(&|s| s.voice_output = false))
        .after(1_200, Event::VoiceOutput { enabled: true })
        .after(0, changed(&|s| s.voice_output = true))
        .done()
}

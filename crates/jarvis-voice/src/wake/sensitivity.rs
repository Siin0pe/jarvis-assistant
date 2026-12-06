//! The wake word's sensitivity: `CoreSettings::wake_threshold`, 0 to 100
//! (§6.1), and the score a classifier must pass at that setting.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use jarvis_protocol::CoreSettings;

/// The setting the HUD shows: 0 is the least sensitive, 100 the most.
const MAX_SENSITIVITY: u8 = 100;

/// How readily the wake word fires, from `CoreSettings::wake_threshold`.
///
/// The classifier gives a score in `[0, 1]` every 80 ms; the wake word fires
/// when it reaches `1 - sensitivity / 100`. The default setting, 2, is a
/// score of 0.98: the published « Jarvis » classifier (JAR-90, essai2) runs
/// without its personal verifier in the app, and on the human's held-out
/// takes it keeps 0.58 recall there with no false wake in the room, against
/// 56 an hour at 0.5 (docs/research/wakeword-data.md, « The published
/// model »). At 0 nothing wakes Jarvis, at 100 any speech does: the user's
/// choice at either end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WakeSensitivity(u8);

impl WakeSensitivity {
    /// The sensitivity of a setting; a value past 100 is 100. `CoreSettings`
    /// is checked when it is received, so this only guards the arithmetic.
    #[must_use]
    pub fn new(setting: u8) -> Self {
        Self(setting.min(MAX_SENSITIVITY))
    }

    /// The setting, 0 to 100.
    #[must_use]
    pub fn setting(self) -> u8 {
        self.0
    }

    /// Whether a classifier's score wakes Jarvis at this sensitivity.
    #[must_use]
    pub fn wakes(self, score: f32) -> bool {
        // Compared in hundredths, rather than with a float threshold that
        // 0.3 or 0.7 would round.
        self.0 > 0 && score * f32::from(MAX_SENSITIVITY) >= f32::from(MAX_SENSITIVITY - self.0)
    }
}

impl Default for WakeSensitivity {
    /// `CoreSettings`' default setting.
    fn default() -> Self {
        Self::new(CoreSettings::default().wake_threshold)
    }
}

/// The sensitivity in use, shared between the listening thread, which reads
/// it at every score, and `configure`, which changes it without a restart.
///
/// A clone shares the same value. No lock: one byte, read and written
/// whole.
#[derive(Debug, Clone)]
pub struct SharedSensitivity(Arc<AtomicU8>);

impl SharedSensitivity {
    /// A shared value, first set to `sensitivity`.
    #[must_use]
    pub fn new(sensitivity: WakeSensitivity) -> Self {
        Self(Arc::new(AtomicU8::new(sensitivity.0)))
    }

    /// The sensitivity in use now.
    #[must_use]
    pub fn get(&self) -> WakeSensitivity {
        WakeSensitivity(self.0.load(Ordering::Relaxed))
    }

    /// Changes the sensitivity: the next score is judged with it.
    pub fn set(&self, sensitivity: WakeSensitivity) {
        self.0.store(sensitivity.0, Ordering::Relaxed);
    }

    /// Applies `wake_threshold` from the settings, for `VoiceLink::configure`:
    /// at start and on each `settings.changed`, with no restart.
    pub fn configure(&self, settings: &CoreSettings) {
        self.set(WakeSensitivity::new(settings.wake_threshold));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_setting_is_the_published_model_s_threshold() {
        let default = WakeSensitivity::default();
        assert_eq!(default.setting(), 2);
        assert!(default.wakes(0.98), "JAR-90's essai2: score >= 0.98");
        assert!(default.wakes(0.99));
        assert!(!default.wakes(0.97));
    }

    #[test]
    fn openwakeword_s_threshold_is_setting_50() {
        assert!(WakeSensitivity::new(50).wakes(0.5));
        assert!(!WakeSensitivity::new(50).wakes(0.49));
    }

    #[test]
    fn a_higher_setting_wakes_on_a_lower_score() {
        assert!(WakeSensitivity::new(70).wakes(0.31));
        assert!(!WakeSensitivity::new(70).wakes(0.29));
        assert!(!WakeSensitivity::new(30).wakes(0.69));
        assert!(WakeSensitivity::new(30).wakes(0.71));
    }

    #[test]
    fn the_ends_of_the_scale() {
        assert!(!WakeSensitivity::new(0).wakes(1.0), "0: nothing passes");
        assert!(WakeSensitivity::new(100).wakes(0.0), "100: any speech");
        assert!(!WakeSensitivity::new(1).wakes(0.98));
        assert!(WakeSensitivity::new(1).wakes(0.99));
        assert_eq!(WakeSensitivity::new(200).setting(), 100);
    }

    #[test]
    fn a_change_reaches_every_clone() {
        let shared = SharedSensitivity::new(WakeSensitivity::new(50));
        let listener = shared.clone();
        shared.set(WakeSensitivity::new(80));
        assert_eq!(listener.get(), WakeSensitivity::new(80));
        shared.configure(&CoreSettings {
            wake_threshold: 35,
            ..CoreSettings::default()
        });
        assert_eq!(listener.get().setting(), 35, "from wake_threshold");
    }
}

//! The wake word's sensitivity: `CoreSettings::wake_threshold`, 0 to 100
//! (§6.1), and the score a classifier must pass at that setting.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use jarvis_protocol::CoreSettings;

/// The setting the HUD shows: 0 is the least sensitive, 100 the most.
const MAX_SENSITIVITY: u8 = 100;

/// The setting whose threshold is the one chosen for each stage
/// ([`WakeStage::margin`]): `CoreSettings`' default.
const ANCHOR: i32 = 50;

/// Settings per decade: 20 steps up multiply the margin below 1 by ten.
const STEPS_PER_DECADE: f64 = 20.0;

/// Which score decides whether Jarvis wakes: the classifier's alone, or the
/// personal verifier's where the classifier lets it judge (JAR-130).
///
/// The verifier sharpens the scores near 1, so the same setting asks for a
/// higher score with it: each stage has its own threshold at the default
/// setting, chosen from its own measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WakeStage {
    /// The « Jarvis » classifier of `models.lock` alone.
    Model,
    /// The classifier, then the user's verifier (`jarvis-verifier.onnx`).
    Verifier,
}

impl WakeStage {
    /// How far below 1 a score may be at the default setting, 50: one minus
    /// the threshold chosen for this stage on JAR-90's essai2
    /// (docs/research/wakeword-data.md, « The published model »).
    #[must_use]
    pub fn margin(self) -> f64 {
        match self {
            // 0.98: recall 0.58 on held-out takes of one speaker, no false
            // wake in 0.16 h of room (proposed by JAR-90).
            Self::Model => 0.02,
            // 0.995: recall 0.81, no close word, 0.39 false wakes per hour of
            // held-out real speech (essai2's chosen threshold).
            Self::Verifier => 0.005,
        }
    }
}

/// How readily the wake word fires, from `CoreSettings::wake_threshold`.
///
/// The classifier gives a score in `[0, 1]` every 80 ms. The scale is
/// logarithmic in the margin below 1, so the step is fine where the
/// thresholds that matter sit, near 1 (JAR-130): setting `s` wakes Jarvis on
/// a score of at least `1 - margin * 10^((s - 50) / 20)`, where `margin` is
/// the stage's ([`WakeStage::margin`]). The default, 50, is 0.98 for the
/// classifier alone and 0.995 with the verifier; 30 is 0.998 and 0.9995, 70
/// is 0.8 and 0.95; from 84 (alone) or 97 (verified) any speech wakes
/// Jarvis. At 0 nothing wakes it.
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

    /// How far below 1 a score of `stage` may be: `None` at 0, where nothing
    /// wakes Jarvis.
    #[must_use]
    pub fn margin(self, stage: WakeStage) -> Option<f64> {
        (self.0 > 0).then(|| {
            let steps = f64::from(i32::from(self.0) - ANCHOR);
            stage.margin() * 10_f64.powf(steps / STEPS_PER_DECADE)
        })
    }

    /// Whether a score of `stage` wakes Jarvis at this sensitivity.
    #[must_use]
    pub fn wakes(self, stage: WakeStage, score: f32) -> bool {
        // In f64, where the f32 score and the margin lose nothing: 0.995 as
        // an f32 is 0.99500000477, whose margin stays below 0.005.
        self.margin(stage)
            .is_some_and(|margin| 1.0 - f64::from(score) <= margin)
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
    /// at start and on each `settings.changed`, with no restart. With
    /// `wake_word` off the sensitivity is 0, where nothing wakes Jarvis, and
    /// the setting kept in `wake_threshold` comes back when it is on again.
    pub fn configure(&self, settings: &CoreSettings) {
        let setting = if settings.wake_word {
            settings.wake_threshold
        } else {
            0
        };
        self.set(WakeSensitivity::new(setting));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use WakeStage::{Model, Verifier};

    #[test]
    fn the_default_setting_is_each_stage_s_chosen_threshold() {
        let default = WakeSensitivity::default();
        assert_eq!(default.setting(), 50);
        assert!(default.wakes(Model, 0.98), "JAR-90's essai2 alone: >= 0.98");
        assert!(!default.wakes(Model, 0.979));
        assert!(default.wakes(Verifier, 0.995), "essai2 verified: >= 0.995");
        assert!(!default.wakes(Verifier, 0.994));
    }

    #[test]
    fn the_step_is_fine_near_1() {
        // Twenty steps per decade of the margin.
        let at = |setting, stage| 1.0 - WakeSensitivity::new(setting).margin(stage).unwrap();
        assert!((at(30, Verifier) - 0.9995).abs() < 1e-9);
        assert!((at(70, Verifier) - 0.95).abs() < 1e-9);
        assert!((at(30, Model) - 0.998).abs() < 1e-9);
        assert!((at(70, Model) - 0.8).abs() < 1e-9);
        // Next to the default, a step moves the verified threshold by less
        // than 0.001: the hundredths of JAR-94 jumped from 0.99 to 1.
        for setting in 40..55 {
            let step = at(setting, Verifier) - at(setting + 1, Verifier);
            assert!(step > 0.0 && step < 0.001, "{setting}: {step}");
        }
    }

    #[test]
    fn a_higher_setting_wakes_on_a_lower_score() {
        assert!(WakeSensitivity::new(70).wakes(Model, 0.81));
        assert!(!WakeSensitivity::new(70).wakes(Model, 0.79));
        assert!(!WakeSensitivity::new(30).wakes(Model, 0.997));
        assert!(WakeSensitivity::new(30).wakes(Model, 0.999));
    }

    #[test]
    fn the_ends_of_the_scale() {
        for stage in [Model, Verifier] {
            assert!(
                !WakeSensitivity::new(0).wakes(stage, 1.0),
                "0: nothing passes"
            );
            assert!(
                WakeSensitivity::new(100).wakes(stage, 0.0),
                "100: any speech"
            );
            assert!(WakeSensitivity::new(1).wakes(stage, 1.0));
            assert!(!WakeSensitivity::new(1).wakes(stage, 0.9999));
        }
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

    #[test]
    fn the_wake_word_off_wakes_nothing_and_keeps_its_setting() {
        let shared = SharedSensitivity::new(WakeSensitivity::default());
        let off = CoreSettings {
            wake_word: false,
            wake_threshold: 100,
            ..CoreSettings::default()
        };
        shared.configure(&off);
        for stage in [Model, Verifier] {
            assert!(!shared.get().wakes(stage, 1.0), "off: nothing wakes");
        }
        shared.configure(&CoreSettings {
            wake_word: true,
            ..off
        });
        assert_eq!(shared.get().setting(), 100, "back on, at its setting");
    }
}

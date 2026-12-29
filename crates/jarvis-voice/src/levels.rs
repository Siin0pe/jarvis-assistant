//! Sound levels for the orb (`VoiceLink::levels`, `report_levels`): measured
//! only while reported (HUD visible), published at most 30 times a second
//! (spec §6.5, §6.7).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jarvis_protocol::VoiceLevels;
use tokio::sync::watch;

/// Shortest time between two published levels: 30 a second at most.
pub const LEVELS_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// Level shown as 0: quieter than this is silence on the orb.
const FLOOR_DBFS: f64 = -60.0;

/// The levels' latest-value channel and whether they are reported. Clones
/// share both.
#[derive(Debug, Clone)]
pub struct Levels {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    reported: AtomicBool,
    sender: watch::Sender<VoiceLevels>,
}

impl Default for Levels {
    fn default() -> Self {
        Self::new()
    }
}

impl Levels {
    /// Levels at 0, not reported.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                reported: AtomicBool::new(false),
                sender: watch::Sender::new(VoiceLevels::default()),
            }),
        }
    }

    /// Starts or stops measuring (`report_levels`). Stopping sets the
    /// microphone level back to 0, so the orb never shows an old level when
    /// it is shown again.
    pub fn set_reported(&self, reported: bool) {
        // The flag changes under the channel's lock, where the meter checks
        // it before publishing: no level lands after a reset.
        self.inner.sender.send_if_modified(|levels| {
            self.inner.reported.store(reported, Ordering::Relaxed);
            let changed = !reported && levels.input != 0;
            if changed {
                levels.input = 0;
            }
            changed
        });
    }

    /// Whether levels are measured.
    #[must_use]
    pub(crate) fn is_reported(&self) -> bool {
        self.inner.reported.load(Ordering::Relaxed)
    }

    /// The latest levels (`VoiceLink::levels`).
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<VoiceLevels> {
        self.inner.sender.subscribe()
    }

    /// A meter of the microphone, for the listening thread.
    #[must_use]
    pub fn input_meter(&self) -> InputMeter {
        InputMeter {
            levels: self.clone(),
            sum_of_squares: 0.0,
            count: 0,
            last_sent: None,
        }
    }
}

/// Measures the microphone's level from the samples the listening thread
/// reads, and publishes it to [`Levels`].
#[derive(Debug)]
pub struct InputMeter {
    levels: Levels,
    sum_of_squares: f64,
    count: usize,
    /// When the last level was published, on the clock the caller reads:
    /// the system's in the application, a stepped one in a test.
    last_sent: Option<Duration>,
}

impl InputMeter {
    /// Adds the samples read at `now`. Does nothing while levels are not
    /// reported; otherwise publishes their mean level once
    /// [`LEVELS_INTERVAL`] has passed since the last one.
    pub fn feed(&mut self, samples: &[f32], now: Duration) {
        if !self.levels.is_reported() {
            self.reset(None);
            return;
        }
        self.sum_of_squares += samples
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>();
        self.count += samples.len();
        let due = self
            .last_sent
            .is_none_or(|last| now.saturating_sub(last) >= LEVELS_INTERVAL);
        if !due || self.count == 0 {
            return;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sample count between two levels is far below 2^52"
        )]
        let rms = (self.sum_of_squares / self.count as f64).sqrt();
        let input = level(rms);
        let levels = &self.levels;
        // Under the channel's lock: a `set_reported(false)` that reset the
        // level meanwhile is never overwritten. An unchanged level wakes no
        // reader.
        levels.inner.sender.send_if_modified(|current| {
            let changed = levels.is_reported() && current.input != input;
            if changed {
                current.input = input;
            }
            changed
        });
        self.reset(Some(now));
    }

    /// Starts a new measure, the last level sent at `last_sent`.
    fn reset(&mut self, last_sent: Option<Duration>) {
        self.sum_of_squares = 0.0;
        self.count = 0;
        self.last_sent = last_sent;
    }
}

/// A root mean square of samples in [-1, 1] on the orb's 0 to 100 scale:
/// linear in decibels from [`FLOOR_DBFS`] (0) to full scale (100).
fn level(rms: f64) -> u8 {
    if rms <= 0.0 {
        return 0;
    }
    let dbfs = 20.0 * rms.log10();
    let scaled = ((dbfs - FLOOR_DBFS) / -FLOOR_DBFS * 100.0).clamp(0.0, 100.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=100 just above"
    )]
    let level = scaled.round() as u8;
    level
}

#[cfg(test)]
mod tests {
    use super::{Duration, InputMeter, Levels, VoiceLevels, level, watch};

    const BLOCK: Duration = Duration::from_millis(10);

    /// Feeds one second of 10 ms blocks, block `i` of amplitude
    /// `amplitude(i)`, and counts the published levels.
    fn one_second(
        meter: &mut InputMeter,
        rx: &mut watch::Receiver<VoiceLevels>,
        amplitude: impl Fn(u32) -> f32,
    ) -> usize {
        let start = Duration::ZERO;
        let mut published = 0;
        for i in 0..100 {
            meter.feed(&[amplitude(i); 160], start + BLOCK * i);
            if rx.has_changed().unwrap() {
                rx.mark_unchanged();
                published += 1;
            }
        }
        published
    }

    #[test]
    fn the_scale_runs_from_minus_60_dbfs_to_full_scale() {
        assert_eq!(level(0.0), 0);
        assert_eq!(level(0.000_1), 0);
        assert_eq!(level(0.001), 0);
        assert_eq!(level(0.031_622_8), 50);
        assert_eq!(level(1.0), 100);
        assert_eq!(level(2.0), 100);
    }

    #[test]
    fn at_most_30_levels_a_second_while_reported() {
        let levels = Levels::new();
        let mut rx = levels.subscribe();
        let mut meter = levels.input_meter();
        levels.set_reported(true);
        // A rising level (-60 dBFS to -1 dBFS), so each measure differs.
        let rising = |i: u32| 0.001 * 1.07_f32.powi(i.cast_signed());
        let published = one_second(&mut meter, &mut rx, rising);
        assert!((20..=30).contains(&published), "{published} levels");
        assert!(rx.borrow().input > 90, "{}", rx.borrow().input);
    }

    #[test]
    fn a_steady_level_is_published_once() {
        let levels = Levels::new();
        let mut rx = levels.subscribe();
        let mut meter = levels.input_meter();
        levels.set_reported(true);
        assert_eq!(one_second(&mut meter, &mut rx, |_| 0.5), 1);
        assert_eq!(rx.borrow().input, level(0.5));
    }

    #[test]
    fn nothing_is_published_unless_reported() {
        let levels = Levels::new();
        let mut rx = levels.subscribe();
        let mut meter = levels.input_meter();
        assert_eq!(one_second(&mut meter, &mut rx, |_| 0.5), 0);
        assert_eq!(rx.borrow().input, 0);
    }

    #[test]
    fn stopping_resets_the_microphone_level_and_keeps_the_voice_one() {
        let levels = Levels::new();
        let mut rx = levels.subscribe();
        let mut meter = levels.input_meter();
        levels.set_reported(true);
        levels.inner.sender.send_modify(|l| l.output = 40);
        one_second(&mut meter, &mut rx, |_| 0.5);
        levels.set_reported(false);
        assert_eq!(
            *rx.borrow(),
            VoiceLevels {
                input: 0,
                output: 40
            }
        );
        assert!(!levels.is_reported());
    }

    #[test]
    fn new_levels_are_silent_and_not_reported() {
        let levels = Levels::default();
        assert!(!levels.is_reported());
        assert_eq!(*levels.subscribe().borrow(), VoiceLevels::default());
        assert_eq!(levels.input_meter().count, 0);
    }

    #[test]
    fn stopping_a_meter_that_is_already_silent_publishes_nothing() {
        let levels = Levels::new();
        let rx = levels.subscribe();
        levels.set_reported(false);
        assert!(!rx.has_changed().unwrap(), "no level changed");
    }

    #[test]
    fn starting_to_report_publishes_nothing_by_itself() {
        let levels = Levels::new();
        let rx = levels.subscribe();
        levels.set_reported(true);
        assert!(levels.is_reported());
        assert!(!rx.has_changed().unwrap(), "no level was measured yet");
    }
}

//! The microphone's level while no listening thread reads it: before the
//! voice starts, and while its listening models are not installed. The
//! journey's microphone step draws the level from the moment a microphone
//! is chosen, whether Jarvis can hear his name yet or not.
//!
//! The probe opens the microphone on a thread of its own and feeds only the
//! [`InputMeter`]: no detector, no recognizer, nothing sent to the core but
//! the level. The listening thread takes the microphone over when it opens.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::config::{READ_EVERY, capture_settings};
use crate::capture::{AudioBackend, AudioCapture};
use crate::clock::{Clock, SystemClock};
use crate::levels::Levels;

/// The running probe. Dropping it ends its thread at its next frame, and
/// the microphone with it.
pub(super) struct Probe {
    /// The microphone it reads (`CoreSettings::input_device`), `None` for
    /// the system's default.
    device: Option<String>,
    stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Probe")
            .field("device", &self.device)
            .finish_non_exhaustive()
    }
}

impl Probe {
    /// Starts reading `device` of `audio` into `levels`. A microphone that
    /// cannot open, or that is lost, ends the thread: the level stays at 0,
    /// and the listening thread reports the microphone once it starts.
    pub(super) fn start(
        audio: Arc<dyn AudioBackend>,
        device: Option<String>,
        levels: &Levels,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let mut meter = levels.input_meter();
        let settings = capture_settings(device.clone());
        let spawned = std::thread::Builder::new()
            .name("jarvis-level".to_owned())
            .spawn(move || {
                let mut capture = match AudioCapture::start(audio.as_ref(), &settings) {
                    Ok(capture) => capture,
                    Err(error) => {
                        tracing::debug!(%error, "no microphone level before listening");
                        return;
                    }
                };
                let clock = SystemClock::start();
                let mut raw = Vec::new();
                while !stopped.load(Ordering::Acquire) {
                    raw.clear();
                    let read = capture.read(&mut raw);
                    meter.feed(&raw, clock.now());
                    if let Err(error) = read {
                        tracing::debug!(%error, "the microphone level stopped");
                        return;
                    }
                    clock.sleep(READ_EVERY);
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "the microphone level thread did not start");
        }
        Self { device, stop }
    }

    /// Whether the probe reads `device`.
    pub(super) fn reads(&self, device: Option<&str>) -> bool {
        self.device.as_deref() == device
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

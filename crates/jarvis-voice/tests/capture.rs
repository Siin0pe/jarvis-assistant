//! Microphone capture through its public API, with a fake audio system: the
//! test plays the audio callback (JAR-92).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the fake audio system is test code outside #[test] functions"
)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]

use std::f64::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{AudioDevice, VoiceHealth};
use jarvis_voice::{
    AudioBackend, AudioCapture, CaptureError, CaptureSettings, InputDevice, InputStream,
    SampleSink, StreamFormat, StreamStop,
};
use parking_lot::Mutex;

/// A fake audio system whose microphones the test plugs and unplugs. The
/// sink of the last started capture is handed to the test, which writes
/// into it as an audio callback would.
#[derive(Default)]
struct FakeAudio {
    devices: Mutex<Vec<(AudioDevice, StreamFormat)>>,
    sink: Arc<Mutex<Option<SampleSink>>>,
}

impl FakeAudio {
    fn with(devices: &[(&str, bool, StreamFormat)]) -> Self {
        let audio = Self::default();
        for &(id, is_default, format) in devices {
            audio.plug(id, is_default, format);
        }
        audio
    }

    fn plug(&self, id: &str, is_default: bool, format: StreamFormat) {
        let device = AudioDevice {
            id: id.to_owned(),
            name: format!("Microphone {id}"),
            is_default,
        };
        self.devices.lock().push((device, format));
    }

    fn unplug(&self, id: &str) {
        self.devices.lock().retain(|(d, _)| d.id != id);
    }

    /// The sink of the running capture: the test is its audio callback.
    fn callback(&self) -> SampleSink {
        self.sink.lock().take().expect("a capture started")
    }
}

impl AudioBackend for FakeAudio {
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(self.devices.lock().iter().map(|(d, _)| d.clone()).collect())
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        let devices = self.devices.lock();
        let found = match id {
            None => devices
                .iter()
                .find(|(d, _)| d.is_default)
                .ok_or(CaptureError::NoDevice)?,
            Some(id) => devices
                .iter()
                .find(|(d, _)| d.id == id)
                .ok_or_else(|| CaptureError::DeviceNotFound { id: id.to_owned() })?,
        };
        Ok(Box::new(FakeInput {
            device: found.0.clone(),
            format: found.1,
            sink: Arc::clone(&self.sink),
        }))
    }
}

struct FakeInput {
    device: AudioDevice,
    format: StreamFormat,
    sink: Arc<Mutex<Option<SampleSink>>>,
}

impl InputDevice for FakeInput {
    fn device(&self) -> &AudioDevice {
        &self.device
    }

    fn format(&self) -> StreamFormat {
        self.format
    }

    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn InputStream>, CaptureError> {
        *self.sink.lock() = Some(sink);
        Ok(Box::new(FakeStream))
    }
}

struct FakeStream;

impl InputStream for FakeStream {}

const STEREO_48K: StreamFormat = StreamFormat {
    sample_rate: 48_000,
    channels: 2,
};
const MONO_16K: StreamFormat = StreamFormat {
    sample_rate: 16_000,
    channels: 1,
};

fn settings(device: Option<&str>, buffer: Duration) -> CaptureSettings {
    CaptureSettings {
        device: device.map(str::to_owned),
        buffer,
    }
}

/// `seconds` of a sine at `freq`, interleaved on both channels with
/// opposite noise, so only a real mix gives back the sine.
fn stereo_sine(freq: f64, rate: u32, seconds: f64) -> Vec<f32> {
    let frames = (f64::from(rate) * seconds) as usize;
    (0..frames)
        .flat_map(|i| {
            let s = 0.5 * (2.0 * PI * freq * i as f64 / f64::from(rate)).sin();
            let noise = if i % 2 == 0 { 0.25 } else { -0.25 };
            [(s + noise) as f32, (s - noise) as f32]
        })
        .collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn the_microphones_are_listed_with_the_default_marked() {
    let audio = FakeAudio::with(&[("usb", false, MONO_16K), ("built-in", true, STEREO_48K)]);
    let devices = audio.input_devices().unwrap();
    assert_eq!(devices.len(), 2);
    assert!(devices.iter().any(|d| d.id == "built-in" && d.is_default));
    assert!(devices.iter().any(|d| d.id == "usb" && !d.is_default));
}

#[test]
fn the_chosen_microphone_is_opened_and_the_default_otherwise() {
    let audio = FakeAudio::with(&[("usb", false, MONO_16K), ("built-in", true, STEREO_48K)]);
    let buffer = Duration::from_secs(1);
    let chosen = AudioCapture::start(&audio, &settings(Some("usb"), buffer)).unwrap();
    assert_eq!(chosen.device().id, "usb");
    assert_eq!(chosen.format(), MONO_16K);
    let default = AudioCapture::start(&audio, &settings(None, buffer)).unwrap();
    assert_eq!(default.device().id, "built-in");
}

#[test]
fn stereo_48_khz_becomes_mono_16_khz() {
    let audio = FakeAudio::with(&[("built-in", true, STEREO_48K)]);
    let mut capture = AudioCapture::start(&audio, &settings(None, Duration::from_secs(1))).unwrap();
    let mut callback = audio.callback();
    let input = stereo_sine(440.0, 48_000, 2.0);
    let mut out = Vec::new();
    // Callback blocks of 10 ms, read every 30 ms, as the listening thread does.
    for (i, block) in input.chunks(2 * 480).enumerate() {
        callback.push_interleaved(block, |s| s);
        if i % 3 == 2 {
            let report = capture.read(&mut out).unwrap();
            assert_eq!(report.dropped, 0);
        }
    }
    capture.read(&mut out).unwrap();
    // Two seconds at 16 kHz, less the last block and the delay kept inside.
    assert!(
        (31_500..=32_000).contains(&out.len()),
        "{} samples",
        out.len()
    );
    // The opposite noise cancels out: a 0.5 sine is left (RMS 0.354).
    let level = rms(&out[1_000..]);
    assert!((level - 0.354).abs() < 0.01, "RMS {level}");
}

#[test]
fn a_full_buffer_drops_the_newest_audio_and_says_how_much() {
    let audio = FakeAudio::with(&[("built-in", true, MONO_16K)]);
    // 10 ms at 16 kHz: 160 samples.
    let mut capture =
        AudioCapture::start(&audio, &settings(None, Duration::from_millis(10))).unwrap();
    let mut callback = audio.callback();
    let first: Vec<f32> = (0..400).map(|i| i as f32).collect();
    callback.push_interleaved(&first, |s| s);

    let mut out = Vec::new();
    let report = capture.read(&mut out).unwrap();
    assert_eq!(report.samples, 160);
    assert_eq!(report.dropped, 240);
    assert_eq!(out, first[..160]);

    // Read in time, nothing more is lost, and the count starts again.
    callback.push_interleaved(&[1.0_f32; 100], |s| s);
    let report = capture.read(&mut out).unwrap();
    assert_eq!((report.samples, report.dropped), (100, 0));
}

#[test]
fn an_unplugged_microphone_ends_the_capture_after_its_last_audio() {
    let audio = FakeAudio::with(&[("usb", true, MONO_16K)]);
    let mut capture =
        AudioCapture::start(&audio, &settings(Some("usb"), Duration::from_secs(1))).unwrap();
    let mut callback = audio.callback();
    let stops = callback.stop_reporter();

    callback.push_interleaved(&[0.25_f32; 320], |s| s);
    audio.unplug("usb");
    stops.stop(
        StreamStop::Lost,
        "The requested audio device is not available.",
    );

    let mut out = Vec::new();
    let error = capture.read(&mut out).unwrap_err();
    assert_eq!(out.len(), 320, "the audio before the loss is kept");
    assert!(matches!(error, CaptureError::DeviceLost { .. }), "{error}");
    assert_eq!(error.health(), VoiceHealth::NoDevice);
    // Reading again does not panic and still says it is lost.
    assert!(matches!(
        capture.read(&mut out),
        Err(CaptureError::DeviceLost { .. })
    ));

    // The chosen microphone is gone: no capture, and no silent fallback.
    let again = AudioCapture::start(&audio, &settings(Some("usb"), Duration::from_secs(1)));
    let error = again.unwrap_err();
    assert_eq!(error, CaptureError::DeviceNotFound { id: "usb".into() });
    assert_eq!(error.health(), VoiceHealth::NoDevice);
    assert_eq!(audio.input_devices().unwrap(), vec![]);
}

#[test]
fn a_stream_that_ends_by_itself_is_a_lost_microphone() {
    let audio = FakeAudio::with(&[("usb", true, MONO_16K)]);
    let mut capture = AudioCapture::start(&audio, &settings(None, Duration::from_secs(1))).unwrap();
    drop(audio.callback());
    let error = capture.read(&mut Vec::new()).unwrap_err();
    assert!(matches!(error, CaptureError::DeviceLost { .. }), "{error}");
}

#[test]
fn no_microphone_at_all_is_no_device() {
    let audio = FakeAudio::default();
    let error = AudioCapture::start(&audio, &settings(None, Duration::from_secs(1))).unwrap_err();
    assert_eq!(error, CaptureError::NoDevice);
    assert_eq!(error.health(), VoiceHealth::NoDevice);
}

#[test]
fn an_empty_buffer_is_refused() {
    let audio = FakeAudio::with(&[("usb", true, MONO_16K)]);
    let error = AudioCapture::start(&audio, &settings(None, Duration::ZERO)).unwrap_err();
    assert!(
        matches!(error, CaptureError::InvalidSettings { .. }),
        "{error}"
    );
}

#[test]
fn an_interrupted_stream_asks_to_be_opened_again() {
    let audio = FakeAudio::with(&[("built-in", true, MONO_16K)]);
    let mut capture = AudioCapture::start(&audio, &settings(None, Duration::from_secs(1))).unwrap();
    let callback = audio.callback();
    callback
        .stop_reporter()
        .stop(StreamStop::Interrupted, "the default microphone changed");
    let error = capture.read(&mut Vec::new()).unwrap_err();
    assert!(matches!(error, CaptureError::Interrupted { .. }), "{error}");
    assert!(matches!(error.health(), VoiceHealth::Failed { .. }));
    // The microphone is still there: opening again works.
    assert!(AudioCapture::start(&audio, &settings(None, Duration::from_secs(1))).is_ok());
}

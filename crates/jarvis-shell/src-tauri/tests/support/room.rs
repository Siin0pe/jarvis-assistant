//! A room without a sound device: a microphone that plays clips
//! from files at a sound card's pace, and a loudspeaker that renders the
//! voice in real time, records it, and sends it back into the microphone
//! as a room would, so the echo canceller and the echo filter have
//! Jarvis's own voice to remove.
//!
//! ```text
//! say(clip) ──► queue ──► microphone thread (10 ms a callback) ──► SampleSink ──► listening thread
//!                               ▲ + echo (gain, 16 kHz)
//! Speaker ──► EchoTap ──► RoomOutput::play (10 ms a period, checks stop) ──► recording
//! ```

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jarvis_protocol::AudioDevice;
use jarvis_voice::{
    AudioBackend, AudioOutput, CaptureError, InputDevice, OutputError, SampleSink, Speech,
    StreamFormat,
};
use parking_lot::Mutex;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

/// The microphone's rate, the chain's.
pub(crate) const RATE: u32 = 16_000;
/// One audio callback, and one rendered period of the loudspeaker: WASAPI's
/// default device period, as `jarvis-bench`'s paced devices use.
const PERIOD: Duration = Duration::from_millis(10);
const PERIOD_SAMPLES: usize = 160;
/// How loud Jarvis's voice comes back into the microphone: -12 dB, a
/// loudspeaker a metre away from a laptop's microphone, about.
const ECHO_GAIN: f32 = 0.25;

/// When a clip was heard: its first and its last sample, on the
/// microphone's clock (the sample's callback).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Heard {
    pub(crate) start: Instant,
    pub(crate) end: Instant,
}

/// One sentence played: when its first sound was rendered, when the last
/// period was, and whether a stop cut it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Played {
    pub(crate) start: Instant,
    pub(crate) end: Instant,
    pub(crate) cut: bool,
}

struct Clip {
    samples: Vec<f32>,
    position: usize,
    started: Option<Instant>,
    heard: Option<oneshot::Sender<Heard>>,
}

/// What the microphone and the loudspeaker share.
pub(crate) struct Room {
    origin: Instant,
    clips: Mutex<VecDeque<Clip>>,
    /// Jarvis's voice at 16 kHz, not yet back in the microphone.
    echo: Mutex<VecDeque<f32>>,
    /// Everything the microphone captured, and everything the loudspeaker
    /// rendered, at 16 kHz on the room's timeline.
    microphone: Mutex<Vec<f32>>,
    loudspeaker: Mutex<Vec<f32>>,
    played: Mutex<Vec<Played>>,
    /// Keep the recordings (off for a long run: 30 min is 115 MB each).
    record: AtomicBool,
    sink: Mutex<Option<SampleSink>>,
}

impl Room {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            origin: Instant::now(),
            clips: Mutex::new(VecDeque::new()),
            echo: Mutex::new(VecDeque::new()),
            microphone: Mutex::new(Vec::new()),
            loudspeaker: Mutex::new(Vec::new()),
            played: Mutex::new(Vec::new()),
            record: AtomicBool::new(true),
            sink: Mutex::new(None),
        })
    }

    /// Stops keeping the recordings.
    pub(crate) fn stop_recording(&self) {
        self.record.store(false, Ordering::SeqCst);
        self.microphone.lock().clear();
        self.loudspeaker.lock().clear();
    }

    /// Says `samples` (16 kHz) into the microphone after the clips already
    /// queued; resolves once its last sample was captured.
    pub(crate) async fn say(&self, samples: Vec<f32>) -> Heard {
        let (heard, said) = oneshot::channel();
        self.clips.lock().push_back(Clip {
            samples,
            position: 0,
            started: None,
            heard: Some(heard),
        });
        said.await
            .expect("the microphone stopped before the clip ended")
    }

    /// When a sentence that sounded at `after` or later was cut, waited for
    /// up to `patience`: the loudspeaker notes the cut at its next period.
    pub(crate) async fn cut(&self, after: Instant, patience: Duration) -> Option<Instant> {
        self.wait_played(patience, |played| {
            (played.cut && played.end >= after).then_some(played.end)
        })
        .await
    }

    /// The first sound rendered at or after `after`, waited for up to
    /// `patience`.
    pub(crate) async fn first_sound(&self, after: Instant, patience: Duration) -> Option<Instant> {
        self.wait_played(patience, |played| {
            (played.start >= after).then_some(played.start)
        })
        .await
    }

    /// The first sentence played that `pick` picks, polled each period for
    /// up to `patience`.
    async fn wait_played(
        &self,
        patience: Duration,
        pick: impl Fn(&Played) -> Option<Instant>,
    ) -> Option<Instant> {
        let deadline = Instant::now() + patience;
        loop {
            let found = self.played.lock().iter().find_map(&pick);
            if found.is_some() || Instant::now() >= deadline {
                return found;
            }
            tokio::time::sleep(PERIOD).await;
        }
    }

    /// The microphone's and the loudspeaker's recordings, the same length.
    pub(crate) fn recordings(&self) -> (Vec<f32>, Vec<f32>) {
        let mut microphone = self.microphone.lock().clone();
        let mut loudspeaker = self.loudspeaker.lock().clone();
        let len = microphone.len().max(loudspeaker.len());
        microphone.resize(len, 0.0);
        loudspeaker.resize(len, 0.0);
        (microphone, loudspeaker)
    }

    /// The microphone, for `SystemVoice::with_devices`.
    pub(crate) fn microphone(self: &Arc<Self>) -> Arc<dyn AudioBackend> {
        Arc::new(RoomMicrophone(Arc::clone(self)))
    }

    /// The loudspeaker, for `SystemVoice::with_devices`.
    pub(crate) fn loudspeaker(self: &Arc<Self>) -> Box<dyn AudioOutput> {
        Box::new(RoomOutput(Arc::clone(self)))
    }

    fn sample_index(&self, at: Instant) -> usize {
        let seconds = at.saturating_duration_since(self.origin).as_secs_f64();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a time of the test, positive and far below usize::MAX samples"
        )]
        let index = (seconds * f64::from(RATE)) as usize;
        index
    }

    /// One microphone callback at `at`: the clip under way, or silence,
    /// plus the echo.
    fn capture(&self, at: Instant, block: &mut [f32]) {
        block.fill(0.0);
        let mut clips = self.clips.lock();
        let mut filled = 0;
        while filled < block.len() {
            let Some(clip) = clips.front_mut() else { break };
            clip.started.get_or_insert(at);
            let take = (block.len() - filled).min(clip.samples.len() - clip.position);
            block[filled..filled + take]
                .copy_from_slice(&clip.samples[clip.position..clip.position + take]);
            clip.position += take;
            filled += take;
            if clip.position == clip.samples.len() {
                let mut done = clips.pop_front().expect("the front clip");
                if let (Some(heard), Some(start)) = (done.heard.take(), done.started) {
                    // The test may have stopped waiting.
                    if heard.send(Heard { start, end: at }).is_err() {
                        tracing::warn!("a clip ended with nobody waiting for it");
                    }
                }
            }
        }
        drop(clips);
        let mut echo = self.echo.lock();
        for sample in block.iter_mut() {
            match echo.pop_front() {
                Some(voice) => *sample += voice,
                None => break,
            }
        }
        drop(echo);
        // On the loudspeaker's timeline, so an echo lines up with the voice
        // that made it.
        self.write_at(&self.microphone, at, block);
    }

    fn render(&self, at: Instant, voice: &[f32]) {
        // No echo waits for a microphone not open yet: the voice speaks
        // while the recognizer loads.
        if self.sink.lock().is_some() {
            self.echo
                .lock()
                .extend(voice.iter().map(|sample| sample * ECHO_GAIN));
        }
        self.write_at(&self.loudspeaker, at, voice);
    }

    /// Writes `samples` into `recording` at `at`, while recording.
    fn write_at(&self, recording: &Mutex<Vec<f32>>, at: Instant, samples: &[f32]) {
        if !self.record.load(Ordering::SeqCst) {
            return;
        }
        let mut recording = recording.lock();
        let index = self.sample_index(at);
        if recording.len() < index + samples.len() {
            recording.resize(index + samples.len(), 0.0);
        }
        recording[index..index + samples.len()].copy_from_slice(samples);
    }
}

struct RoomMicrophone(Arc<Room>);

fn device() -> AudioDevice {
    AudioDevice {
        id: "room".to_owned(),
        name: "Room microphone".to_owned(),
        is_default: true,
        processed: false,
    }
}

impl AudioBackend for RoomMicrophone {
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(vec![device()])
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        match id {
            Some(id) if id != "room" => Err(CaptureError::DeviceNotFound { id: id.to_owned() }),
            _ => Ok(Box::new(RoomInput {
                room: Arc::clone(&self.0),
                device: device(),
            })),
        }
    }
}

struct RoomInput {
    room: Arc<Room>,
    device: AudioDevice,
}

impl InputDevice for RoomInput {
    fn device(&self) -> &AudioDevice {
        &self.device
    }

    fn format(&self) -> StreamFormat {
        StreamFormat {
            sample_rate: RATE,
            channels: 1,
        }
    }

    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn Send>, CaptureError> {
        *self.room.sink.lock() = Some(sink);
        let stop = CancellationToken::new();
        let room = Arc::clone(&self.room);
        let running = stop.clone();
        let thread = std::thread::Builder::new()
            .name("room-microphone".to_owned())
            .spawn(move || {
                let mut block = vec![0.0_f32; PERIOD_SAMPLES];
                let mut next = Instant::now();
                while !running.is_cancelled() {
                    room.capture(next, &mut block);
                    if let Some(sink) = room.sink.lock().as_mut() {
                        sink.push_interleaved(&block, |sample| sample);
                    }
                    // Absolute deadlines, as a sound card's clock.
                    next += PERIOD;
                    std::thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            })
            .map_err(|error| CaptureError::Backend {
                reason: format!("cannot start the room microphone: {error}"),
            })?;
        Ok(Box::new(Capture {
            stop,
            thread: Some(thread),
        }))
    }
}

/// The running capture: dropping it stops the thread.
struct Capture {
    stop: CancellationToken,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.cancel();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the room microphone panicked");
        }
    }
}

struct RoomOutput(Arc<Room>);

impl AudioOutput for RoomOutput {
    /// Notes the sentence at its first sound, so a test sees it while it
    /// plays, then its end, or the cut.
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let voice = to_16k(&speech.samples, speech.sample_rate);
        let mut next = Instant::now();
        let mut noted = None;
        let mut cut = false;
        for period in voice.chunks(PERIOD_SAMPLES) {
            if stop.is_cancelled() {
                cut = true;
                break;
            }
            if noted.is_none() && period.iter().any(|sample| sample.abs() > 1e-4) {
                let mut played = self.0.played.lock();
                played.push(Played {
                    start: next,
                    end: next,
                    cut: false,
                });
                noted = Some(played.len() - 1);
            }
            self.0.render(next, period);
            next += PERIOD;
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        if let Some(index) = noted {
            let mut played = self.0.played.lock();
            played[index].end = if cut { Instant::now() } else { next };
            played[index].cut = cut;
        }
        Ok(())
    }
}

/// Linear interpolation to 16 kHz: the room's acoustic path, not the
/// chain's resampler (the echo canceller's reference goes through rubato).
fn to_16k(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(RATE);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "sample positions of one sentence"
    )]
    let resampled = {
        let out = (samples.len() as f64 / step) as usize;
        (0..out)
            .map(|i| {
                let position = i as f64 * step;
                let index = position as usize;
                let fraction = (position - index as f64) as f32;
                let next = samples.get(index + 1).copied().unwrap_or(samples[index]);
                samples[index] * (1.0 - fraction) + next * fraction
            })
            .collect()
    };
    resampled
}

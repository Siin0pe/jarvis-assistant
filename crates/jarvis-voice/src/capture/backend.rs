//! What [`AudioCapture`](crate::AudioCapture) needs from the system: list
//! the microphones and open one. [`SystemAudio`](crate::SystemAudio)
//! implements it with cpal; tests give a fake source.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jarvis_protocol::AudioDevice;

use super::error::CaptureError;

/// The audio system, as the capture sees it (ADR-0014: the system's own
/// code stays behind this trait).
pub trait AudioBackend: Send + Sync {
    /// The microphones, the system default marked.
    ///
    /// # Errors
    ///
    /// [`CaptureError::Backend`] when the audio system cannot list them.
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError>;

    /// Opens the microphone whose [`AudioDevice::id`] is `id`, or the system
    /// default when `id` is `None`. Nothing is captured until
    /// [`InputDevice::start`].
    ///
    /// # Errors
    ///
    /// [`CaptureError::NoDevice`] when there is no default microphone,
    /// [`CaptureError::DeviceNotFound`] when no microphone has this id, and
    /// [`CaptureError::Backend`] when the audio system refuses it.
    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError>;
}

/// An opened microphone, not capturing yet.
pub trait InputDevice: Send {
    /// The microphone this is.
    fn device(&self) -> &AudioDevice;

    /// The format the microphone will capture in.
    fn format(&self) -> StreamFormat;

    /// Starts capturing into `sink`. Capture stops when the returned value
    /// (the running stream) is dropped.
    ///
    /// # Errors
    ///
    /// [`CaptureError::Backend`] when the stream cannot be built or started,
    /// [`CaptureError::DeviceLost`] when the microphone went away meanwhile.
    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn Send>, CaptureError>;
}

/// The native format of a microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamFormat {
    /// Frames per second.
    pub sample_rate: u32,
    /// Interleaved channels per frame.
    pub channels: u16,
}

/// State shared by the audio callback and the reader.
#[derive(Debug, Default)]
pub(crate) struct SinkState {
    /// Frames the callback could not write because the ring was full.
    pub(crate) dropped: AtomicU64,
    /// Why the stream stopped, once it did.
    pub(crate) stopped: OnceLock<CaptureError>,
}

/// Where the audio callback writes: a lock-free ring of mono frames at the
/// microphone's rate. Writing never blocks nor allocates; when the ring is
/// full, the newest frames are dropped and counted.
#[derive(Debug)]
pub struct SampleSink {
    producer: rtrb::Producer<f32>,
    channels: usize,
    state: Arc<SinkState>,
}

impl SampleSink {
    pub(crate) fn new(producer: rtrb::Producer<f32>, channels: u16, state: Arc<SinkState>) -> Self {
        Self {
            producer,
            channels: usize::from(channels),
            state,
        }
    }

    /// Mixes interleaved frames down to mono and writes them, converting
    /// each sample with `to_f32`. Call it from the audio callback.
    pub fn push_interleaved<T: Copy>(&mut self, data: &[T], to_f32: impl Fn(T) -> f32) {
        let frames = data.len() / self.channels;
        let written = frames.min(self.producer.slots());
        if written < frames {
            self.state
                .dropped
                .fetch_add((frames - written) as u64, Ordering::Relaxed);
        }
        if written == 0 {
            return;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a channel count is far below f32's exact integers"
        )]
        let scale = 1.0 / self.channels as f32;
        // `written` is at most the free slots, so the chunk is always there.
        if let Ok(chunk) = self.producer.write_chunk_uninit(written) {
            chunk.fill_from_iter(
                data.chunks_exact(self.channels)
                    .map(|frame| frame.iter().map(|&s| to_f32(s)).sum::<f32>() * scale),
            );
        }
    }

    /// The handle the error callback uses to say the stream stopped.
    #[must_use]
    pub fn stop_reporter(&self) -> StopReporter {
        StopReporter(Arc::clone(&self.state))
    }
}

/// Tells the reader that the stream stopped for good.
#[derive(Debug, Clone)]
pub struct StopReporter(Arc<SinkState>);

impl StopReporter {
    /// Records why the stream stopped: [`CaptureError::DeviceLost`],
    /// [`CaptureError::Interrupted`] or [`CaptureError::Backend`]. The
    /// reader returns it once the audio before it is read. Only the first
    /// stop is kept.
    pub fn stop(&self, error: CaptureError) {
        // A later stop adds nothing: the first one ended the capture.
        if let Err(error) = self.0.stopped.set(error) {
            tracing::debug!(%error, "microphone stream already stopped");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, CaptureError, Ordering, SampleSink, SinkState};

    fn sink(capacity: usize, channels: u16) -> (SampleSink, rtrb::Consumer<f32>, Arc<SinkState>) {
        let (producer, consumer) = rtrb::RingBuffer::new(capacity);
        let state = Arc::new(SinkState::default());
        (
            SampleSink::new(producer, channels, Arc::clone(&state)),
            consumer,
            state,
        )
    }

    fn drain(consumer: &mut rtrb::Consumer<f32>) -> Vec<f32> {
        std::iter::from_fn(|| consumer.pop().ok()).collect()
    }

    #[test]
    fn stereo_frames_are_mixed_to_mono() {
        let (mut sink, mut consumer, _) = sink(8, 2);
        sink.push_interleaved(&[1.0_f32, 0.0, 0.5, 0.5, -1.0, -0.5], |s| s);
        assert_eq!(drain(&mut consumer), vec![0.5, 0.5, -0.75]);
    }

    #[test]
    fn integer_samples_are_converted() {
        let (mut sink, mut consumer, _) = sink(8, 1);
        sink.push_interleaved(&[i16::MAX, 0, i16::MIN], |s| f32::from(s) / 32_768.0);
        let mono = drain(&mut consumer);
        assert_eq!(mono[1..], [0.0, -1.0]);
        assert!((mono[0] - 1.0).abs() < 1e-4, "{}", mono[0]);
    }

    #[test]
    fn a_full_ring_drops_and_counts_the_newest_frames() {
        let (mut sink, mut consumer, state) = sink(4, 1);
        sink.push_interleaved(&[1.0_f32, 2.0, 3.0], |s| s);
        sink.push_interleaved(&[4.0_f32, 5.0, 6.0], |s| s);
        assert_eq!(drain(&mut consumer), vec![1.0, 2.0, 3.0, 4.0]);
        assert_eq!(state.dropped.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn only_the_first_stop_is_kept() {
        let (sink, _consumer, state) = sink(4, 1);
        let reporter = sink.stop_reporter();
        let lost = CaptureError::DeviceLost {
            reason: "unplugged".into(),
        };
        reporter.stop(lost.clone());
        reporter.stop(CaptureError::Interrupted {
            reason: "stream invalidated".into(),
        });
        assert_eq!(state.stopped.get(), Some(&lost));
    }

    #[test]
    fn an_incomplete_frame_at_the_end_is_not_a_frame() {
        let (mut sink, mut consumer, state) = sink(8, 2);
        sink.push_interleaved(&[1.0_f32, 0.0, 0.5], |s| s);
        assert_eq!(drain(&mut consumer), vec![0.5]);
        assert_eq!(state.dropped.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_cloned_stop_reporter_reports_to_the_same_capture() {
        let (sink, _consumer, state) = sink(4, 1);
        let reporter = sink.stop_reporter();
        let clone = reporter.clone();
        assert!(
            Arc::ptr_eq(&reporter.0, &clone.0),
            "a clone reports to the same capture"
        );
        let lost = CaptureError::DeviceLost {
            reason: "unplugged".into(),
        };
        clone.stop(lost.clone());
        assert_eq!(state.stopped.get(), Some(&lost));
    }
}

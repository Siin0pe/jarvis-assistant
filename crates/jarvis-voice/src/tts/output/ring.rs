//! The ring between the playback thread and the output callback, and its
//! stop. No cpal here: tests drive the callback side themselves.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::super::ports::OutputError;
use crate::clock::Clock;
use crate::vad::samples_in;

/// Audio the ring holds, ahead of the device: §6.1's 100 ms budget for
/// speech to stop, so even audio a stop missed could never sound longer.
/// [`Feed::play`] returns once its last sample is in the ring, so the next
/// sentence follows without a gap.
const RING: Duration = Duration::from_millis(100);

/// How long the playback thread waits for room in the ring before it looks
/// again, and checks the stop: within the 10 ms of audio that
/// [`AudioOutput::play`](super::super::ports::AudioOutput::play) promises.
/// rtrb has no notification of free room: the thread polls, only while a
/// sentence plays or its end is awaited.
const WAIT: Duration = Duration::from_millis(5);

/// The longest wait for the ring to empty: the audio it holds, twice, as the
/// callback takes it a buffer at a time.
const DRAIN: Duration = Duration::from_millis(200);

/// What the playback thread and the callback share.
#[derive(Debug, Default)]
struct Shared {
    /// Raised by a stop: the callback empties the ring before its next copy.
    flush: AtomicBool,
    /// Why the stream stopped, set once by its error callback.
    failure: OnceLock<String>,
}

/// The playback thread's end of the ring.
pub(super) struct Feed {
    producer: rtrb::Producer<f32>,
    shared: Arc<Shared>,
    /// The time the wait for room is measured on.
    clock: Arc<dyn Clock>,
}

/// The callback's end of the ring.
pub(super) struct Tap {
    consumer: rtrb::Consumer<f32>,
    shared: Arc<Shared>,
}

/// Reports a failure of the stream, from its error callback.
#[derive(Clone)]
pub(super) struct Failures(Arc<Shared>);

/// A ring of [`RING`] of mono audio at `sample_rate`, its waits on `clock`.
pub(super) fn channel(sample_rate: u32, clock: Arc<dyn Clock>) -> (Feed, Tap, Failures) {
    let capacity = samples_in(RING, sample_rate).unwrap_or(usize::MAX).max(1);
    let (producer, consumer) = rtrb::RingBuffer::new(capacity);
    let shared = Arc::new(Shared::default());
    (
        Feed {
            producer,
            shared: Arc::clone(&shared),
            clock,
        },
        Tap {
            consumer,
            shared: Arc::clone(&shared),
        },
        Failures(shared),
    )
}

impl Failures {
    /// The stream stopped: the next sentence opens the output again.
    pub(super) fn fail(&self, reason: String) {
        if self.0.failure.set(reason).is_ok() {
            tracing::warn!("audio output stopped");
        }
    }
}

impl Feed {
    /// Whether the stream stopped.
    pub(super) fn failed(&self) -> bool {
        self.shared.failure.get().is_some()
    }

    /// Writes `samples` into the ring as room frees up, and returns once the
    /// last one is in, or at once when `stop` is cancelled: the callback
    /// then drops what is left in the ring.
    pub(super) fn play(
        &mut self,
        samples: &[f32],
        stop: &CancellationToken,
    ) -> Result<(), OutputError> {
        let mut rest = samples;
        loop {
            if stop.is_cancelled() {
                self.shared.flush.store(true, Ordering::Release);
                return Ok(());
            }
            if let Some(reason) = self.shared.failure.get() {
                return Err(OutputError::Device(reason.clone()));
            }
            let room = self.producer.slots().min(rest.len());
            if room > 0
                && let Ok(chunk) = self.producer.write_chunk_uninit(room)
            {
                let written = chunk.fill_from_iter(rest[..room].iter().copied());
                rest = &rest[written..];
            }
            if rest.is_empty() {
                return Ok(());
            }
            self.clock.sleep(WAIT);
        }
    }

    /// Waits until the callback took all that is in the ring; `stop` drops
    /// it. No longer than [`DRAIN`], if the device stopped asking for audio.
    pub(super) fn finish(&self, stop: &CancellationToken) {
        let mut waited = Duration::ZERO;
        while self.producer.slots() < self.producer.buffer().capacity()
            && !self.failed()
            && waited < DRAIN
        {
            if stop.is_cancelled() {
                self.shared.flush.store(true, Ordering::Release);
                return;
            }
            self.clock.sleep(WAIT);
            waited += WAIT;
        }
    }
}

impl Tap {
    /// Fills `data`, `channels` interleaved, with the ring's audio, and
    /// silence past it. Empties the ring first after a stop. Wait-free, and
    /// one commit to the ring per call.
    pub(super) fn fill<T: Copy>(
        &mut self,
        data: &mut [T],
        channels: usize,
        from_f32: impl Fn(f32) -> T,
    ) {
        if self.shared.flush.swap(false, Ordering::Acquire) {
            let queued = self.consumer.slots();
            if let Ok(chunk) = self.consumer.read_chunk(queued) {
                chunk.commit_all();
            }
        }
        let mut frames = data.chunks_mut(channels.max(1));
        let wanted = frames.len().min(self.consumer.slots());
        if let Ok(chunk) = self.consumer.read_chunk(wanted) {
            let (first, second) = chunk.as_slices();
            // Samples first: `zip` pulls its left side before its right
            // one, so a frame taken with no sample left would be skipped
            // and keep the device's stale audio.
            for (&sample, frame) in first.iter().chain(second).zip(frames.by_ref()) {
                frame.fill(from_f32(sample));
            }
            chunk.commit_all();
        }
        for frame in frames {
            frame.fill(from_f32(0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::{
        Arc, CancellationToken, Clock, DRAIN, Duration, Failures, Feed, Ordering, OutputError, Tap,
        WAIT, channel,
    };
    use crate::clock::{SteppedClock, SystemClock};

    /// A ring on the system's clock: short audio fits, nothing waits.
    fn system_ring() -> (Feed, Tap, Failures) {
        channel(16_000, Arc::new(SystemClock::start()))
    }

    #[test]
    fn the_callback_copies_each_sample_to_every_channel_then_silence() {
        let (mut feed, mut tap, _) = system_ring();
        feed.play(&[0.5, -0.5], &CancellationToken::new()).unwrap();
        let mut data = vec![9.0; 6];
        tap.fill(&mut data, 2, |s| s);
        assert_eq!(data, vec![0.5, 0.5, -0.5, -0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_stop_drops_the_audio_still_in_the_ring() {
        let (mut feed, mut tap, _) = system_ring();
        feed.play(&[0.5; 100], &CancellationToken::new()).unwrap();
        let stop = CancellationToken::new();
        stop.cancel();
        feed.play(&[0.5; 10], &stop).unwrap();
        let mut data = vec![9.0; 8];
        tap.fill(&mut data, 2, |s| s);
        assert_eq!(data, vec![0.0; 8]);
    }

    #[test]
    fn a_sentence_longer_than_the_ring_waits_for_room_and_a_stop_ends_the_wait() {
        let clock = Arc::new(SteppedClock::new());
        let (mut feed, _tap, _) = channel(16_000, Arc::clone(&clock) as Arc<dyn Clock>);
        let shared = Arc::clone(&feed.shared);
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        let (ready, registered) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let player = std::thread::spawn(move || {
            let _worker = worker_clock.worker();
            ready.send(()).expect("the test drives the clock");
            // 1 s of audio, 100 ms of ring, nobody reading: only the stop
            // ends it.
            feed.play(&vec![0.1; 16_000], &stop).unwrap();
        });
        registered.recv().expect("the playback thread started");
        // It fills the ring at once, then waits for room every 5 ms.
        clock.advance(Duration::from_millis(50));
        assert_eq!(clock.now(), Duration::from_millis(50));
        cancel.cancel();
        clock.wake();
        player.join().expect("the playback thread ends");
        assert!(shared.flush.load(Ordering::Acquire));
    }

    #[test]
    fn a_speech_is_finished_once_the_callback_took_its_last_sample() {
        let clock = Arc::new(SteppedClock::new());
        let (mut feed, mut tap, _) = channel(16_000, Arc::clone(&clock) as Arc<dyn Clock>);
        let stop = CancellationToken::new();
        feed.play(&[0.5; 100], &stop).unwrap();
        let (ready, registered) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let player = std::thread::spawn(move || {
            let _worker = worker_clock.worker();
            ready.send(()).expect("the test drives the clock");
            feed.finish(&stop);
            done.send(()).expect("the test waits for it");
            // Nobody reads any more: it does not wait for ever.
            feed.play(&[0.5; 100], &stop).unwrap();
            feed.finish(&stop);
        });
        registered.recv().expect("the playback thread started");
        clock.advance(Duration::from_millis(20));
        assert!(finished.try_recv().is_err(), "the ring still holds audio");
        tap.fill(&mut [0.0_f32; 100], 1, |s| s);
        clock.advance(WAIT);
        finished.recv().expect("the ring is empty");
        clock.advance(DRAIN + WAIT);
        player.join().expect("the playback thread ends");
    }

    #[test]
    fn a_stop_while_a_speech_finishes_drops_its_end() {
        let (mut feed, mut tap, _) = system_ring();
        let stop = CancellationToken::new();
        feed.play(&[0.5; 100], &stop).unwrap();
        stop.cancel();
        feed.finish(&stop);
        let mut data = vec![9.0; 8];
        tap.fill(&mut data, 1, |s| s);
        assert_eq!(data, vec![0.0; 8]);
    }

    #[test]
    fn a_failed_stream_is_an_error_for_the_sentence() {
        let (mut feed, _tap, failures) = system_ring();
        failures.fail("unplugged".to_owned());
        assert!(feed.failed());
        let played = feed.play(&vec![0.1; 16_000], &CancellationToken::new());
        assert_eq!(played, Err(OutputError::Device("unplugged".to_owned())));
    }

    #[test]
    fn a_stream_with_no_channel_writes_one_sample_per_frame() {
        let (mut feed, mut tap, _) = system_ring();
        feed.play(&[0.5, -0.5], &CancellationToken::new()).unwrap();
        let mut data = vec![9.0; 3];
        tap.fill(&mut data, 0, |s| s);
        assert_eq!(data, vec![0.5, -0.5, 0.0]);
    }
}

//! The ring between the playback thread and the output callback, its stop,
//! and the resampling to the device's rate. No cpal here: tests drive the
//! callback side themselves.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::super::ports::OutputError;

/// Audio the ring holds, ahead of the device: §6.1's 100 ms budget for
/// speech to stop, so even audio a stop missed could never sound longer.
/// [`Feed::play`] returns once its last sample is in the ring, so the next
/// sentence follows without a gap.
const RING: Duration = Duration::from_millis(100);

/// How long the playback thread waits for room in the ring before it looks
/// again, and checks the stop: within the 10 ms of audio that
/// [`AudioOutput::play`](super::super::ports::AudioOutput::play) promises.
const WAIT: Duration = Duration::from_millis(5);

/// What the playback thread and the callback share.
#[derive(Debug, Default)]
pub(super) struct Shared {
    /// Raised by a stop: the callback empties the ring before its next copy.
    flush: AtomicBool,
    /// Why the stream stopped, set once by its error callback.
    failure: OnceLock<String>,
}

impl Shared {
    /// The stream stopped: the next sentence opens the output again.
    pub(super) fn fail(&self, reason: String) {
        if self.failure.set(reason).is_ok() {
            tracing::warn!("audio output stopped");
        }
    }

    pub(super) fn failure(&self) -> Option<&str> {
        self.failure.get().map(String::as_str)
    }
}

/// The playback thread's end of the ring.
pub(super) struct Feed {
    producer: rtrb::Producer<f32>,
}

/// The callback's end of the ring.
pub(super) struct Tap {
    consumer: rtrb::Consumer<f32>,
}

/// A ring of [`RING`] of mono audio at `sample_rate`.
pub(super) fn channel(sample_rate: u32) -> (Feed, Tap) {
    let capacity = usize::try_from(RING.as_millis() * u128::from(sample_rate) / 1_000)
        .unwrap_or(usize::MAX)
        .max(1);
    let (producer, consumer) = rtrb::RingBuffer::new(capacity);
    (Feed { producer }, Tap { consumer })
}

impl Feed {
    /// Writes `samples` into the ring as room frees up, and returns once the
    /// last one is in, or at once when `stop` is cancelled: the callback
    /// then drops what is left in the ring.
    pub(super) fn play(
        &mut self,
        samples: &[f32],
        stop: &CancellationToken,
        shared: &Shared,
    ) -> Result<(), OutputError> {
        let mut rest = samples;
        loop {
            if stop.is_cancelled() {
                shared.flush.store(true, Ordering::Release);
                return Ok(());
            }
            if let Some(reason) = shared.failure() {
                return Err(OutputError::Device(reason.to_owned()));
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
            std::thread::sleep(WAIT);
        }
    }
}

impl Tap {
    /// Fills `data`, `channels` interleaved, with the ring's audio, and
    /// silence past it. Empties the ring first after a stop. Wait-free.
    pub(super) fn fill<T: Copy>(
        &mut self,
        data: &mut [T],
        channels: usize,
        shared: &Shared,
        from_f32: impl Fn(f32) -> T,
    ) {
        if shared.flush.swap(false, Ordering::Acquire) {
            let queued = self.consumer.slots();
            if let Ok(chunk) = self.consumer.read_chunk(queued) {
                chunk.commit_all();
            }
        }
        for frame in data.chunks_mut(channels.max(1)) {
            let value = from_f32(self.consumer.pop().unwrap_or(0.0));
            frame.fill(value);
        }
    }
}

/// Linear resampling of a sentence from `from` to `to` hertz. Enough for
/// speech, and it takes a whole sentence at once: rubato's FFT resampler,
/// used for the microphone, keeps up to a block inside it, which a
/// sentence's end would have to flush.
pub(super) fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || samples.is_empty() {
        return samples.to_vec();
    }
    let len = u64::try_from(samples.len()).unwrap_or(u64::MAX) * u64::from(to) / u64::from(from);
    let step = f64::from(from) / f64::from(to);
    let last = samples.len() - 1;
    (0..len)
        .map(|i| {
            #[expect(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a sentence's sample positions stay far below 2^52"
            )]
            let (at, fraction) = {
                let position = i as f64 * step;
                (position as usize, (position - position.floor()) as f32)
            };
            let a = samples[at.min(last)];
            let b = samples[(at + 1).min(last)];
            a + (b - a) * fraction
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn drain(tap: &mut Tap, shared: &Shared, frames: usize) -> Vec<f32> {
        let mut data = vec![0.0; frames * 2];
        tap.fill(&mut data, 2, shared, |s| s);
        data.chunks(2).map(|frame| frame[0]).collect()
    }

    #[test]
    fn the_callback_copies_each_sample_to_every_channel_then_silence() {
        let (mut feed, mut tap) = channel(16_000);
        let shared = Shared::default();
        feed.play(&[0.5, -0.5], &CancellationToken::new(), &shared)
            .unwrap();
        let mut data = vec![9.0; 6];
        tap.fill(&mut data, 2, &shared, |s| s);
        assert_eq!(data, vec![0.5, 0.5, -0.5, -0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_stop_drops_the_audio_still_in_the_ring() {
        let (mut feed, mut tap) = channel(16_000);
        let shared = Shared::default();
        feed.play(&[0.5; 100], &CancellationToken::new(), &shared)
            .unwrap();
        let stop = CancellationToken::new();
        stop.cancel();
        feed.play(&[0.5; 10], &stop, &shared).unwrap();
        assert_eq!(drain(&mut tap, &shared, 4), vec![0.0; 4]);
    }

    #[test]
    fn a_sentence_longer_than_the_ring_waits_for_room_and_a_stop_ends_the_wait() {
        let (mut feed, _tap) = channel(16_000);
        let shared = Shared::default();
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        let started = Instant::now();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            cancel.cancel();
        });
        // 1 s of audio, 100 ms of ring, nobody reading: only the stop ends it.
        feed.play(&vec![0.1; 16_000], &stop, &shared).unwrap();
        stopper.join().unwrap();
        let waited = started.elapsed();
        assert!(waited >= Duration::from_millis(50), "{waited:?}");
        assert!(shared.flush.load(Ordering::Acquire));
    }

    #[test]
    fn a_failed_stream_is_an_error_for_the_sentence() {
        let (mut feed, _tap) = channel(16_000);
        let shared = Shared::default();
        shared.fail("unplugged".to_owned());
        let played = feed.play(&vec![0.1; 16_000], &CancellationToken::new(), &shared);
        assert_eq!(played, Err(OutputError::Device("unplugged".to_owned())));
    }

    #[test]
    fn resampling_keeps_the_duration_and_the_shape() {
        let ramp: Vec<f32> = (0..220_u16).map(|i| f32::from(i) / 220.0).collect();
        let out = resample(&ramp, 22_050, 48_000);
        assert_eq!(out.len(), 478);
        assert!(out.windows(2).all(|pair| pair[1] >= pair[0]));
        assert_eq!(resample(&ramp, 16_000, 16_000), ramp);
    }
}

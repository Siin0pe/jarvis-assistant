//! The stop measure on a paced device, its threads left asleep as a
//! loaded runner leaves them.

use jarvis_protocol::Lang;
use jarvis_voice::clock::SystemClock;

use super::super::device::DeviceOutput;
use super::*;
use crate::tts::fake::{FAKE_SAMPLE_RATE, FakeVoice};

/// The system's clock: these tests check a real stop budget and a real
/// pace, which a stepped clock cannot make reliable (ADR-0068).
fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock::start())
}

/// 0.1 s of sound per character, after `cost`.
fn tone(cost: Duration) -> Box<dyn TtsEngine> {
    Box::new(FakeVoice::new(cost, Duration::ZERO, Duration::from_millis(100)).with_level(0.25))
}

fn plan(trials: usize) -> StopPlan {
    StopPlan {
        trials,
        earliest: Duration::from_millis(200),
        latest: Duration::from_millis(600),
        device_buffer: Duration::from_millis(20),
        timeout: Duration::from_secs(5),
    }
}

fn answer(sentences: &[&str]) -> Answer {
    Answer {
        lang: Lang::Fr,
        sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn settings() -> SpeakerSettings {
    SpeakerSettings {
        min_sentence_chars: 0,
    }
}

/// One stop `at` after the first sound of a 2.1 s sentence, played
/// through the output `wrap` makes of the device's.
fn one_stop(at: Duration, wrap: impl FnOnce(DeviceOutput) -> Box<dyn AudioOutput>) -> StopTrial {
    let mut plan = plan(1);
    plan.earliest = at;
    plan.latest = at;
    let clock = clock();
    let device =
        PacedDevice::start(FAKE_SAMPLE_RATE, plan.device_buffer, Arc::clone(&clock)).unwrap();
    let output = wrap(device.output());
    let answers = [answer(&["Vingt caractères ici."])];
    let engine = tone(Duration::from_millis(5));
    run_stops(
        engine,
        &device,
        output,
        &answers,
        &settings(),
        &plan,
        &clock,
    )
    .unwrap()
    .trials[0]
}

#[test]
fn a_stop_silences_the_device_within_its_buffer() {
    // Each sentence lasts 2 s: every stop falls in a sentence.
    let answers = [answer(&["Vingt caractères ici.", "Et vingt de plus, là."])];
    let engine = tone(Duration::from_millis(5));
    let trials = measure_stops(
        engine,
        FAKE_SAMPLE_RATE,
        &answers,
        &settings(),
        &plan(3),
        &clock(),
    )
    .unwrap()
    .trials;
    assert_eq!(trials.len(), 3);
    for trial in &trials {
        assert!(trial.at.in_sentence(), "{trial:?}");
        // Without the stop the sound would go on for more than 1.4 s;
        // with it, about 35 ms (buffer, a look, a period), 178 ms on a
        // loaded macOS runner: the limit sits far from both.
        assert!(trial.silence_ms < 700.0, "{trial:?}");
        assert!(trial.ended_ms < 700.0, "{trial:?}");
        // Planned between 0.2 and 0.6 s; a late sleep only adds.
        assert!(
            (0.19..1.5).contains(&trial.after_first_sound_seconds),
            "{trial:?}"
        );
    }
}

/// An output whose first sentence reaches the device late, as when the
/// system leaves the playback thread waiting after `tts.started`.
struct LateOutput {
    inner: DeviceOutput,
    late: Option<Duration>,
}

impl AudioOutput for LateOutput {
    fn play(
        &mut self,
        speech: &jarvis_voice::Speech,
        stop: &tokio_util::sync::CancellationToken,
    ) -> Result<(), jarvis_voice::OutputError> {
        if let Some(late) = self.late.take() {
            std::thread::sleep(late);
        }
        self.inner.play(speech, stop)
    }
}

#[test]
fn a_playback_thread_late_after_tts_started_still_stops_in_the_sentence() {
    // The first sentence reaches the device 500 ms after `tts.started`,
    // past the stop's 200 ms: timed from `tts.started`, the stop fell
    // before any sound (macOS CI). Timed from the device, it falls in
    // the sentence. A loaded runner can leave the playback thread asleep
    // past the 20 ms buffer, so the device may be starved at the stop
    // (macOS CI): inside the sentence, but with no sound to cut
    // (`StopAt::Starved`). Both are past the first sound; only a stop
    // timed from `tts.started` falls in a gap before it.
    let trial = one_stop(Duration::from_millis(200), |inner| {
        Box::new(LateOutput {
            inner,
            late: Some(Duration::from_millis(500)),
        })
    });
    assert!(trial.at.in_sentence(), "{trial:?}");
    assert!(trial.silence_ms < 700.0, "{trial:?}");
}

/// Which thread of the device the system leaves asleep.
#[derive(Clone, Copy)]
enum Asleep {
    /// The playback thread, between two writes: the buffer runs dry.
    Writer(Duration),
    /// The render thread: the buffer plays later.
    Render(Duration),
}

/// An output that writes the first `after` of a sentence, then leaves
/// one of the device's threads asleep, then writes the rest.
struct StallingOutput {
    inner: DeviceOutput,
    after: Duration,
    asleep: Asleep,
}

impl AudioOutput for StallingOutput {
    fn play(
        &mut self,
        speech: &jarvis_voice::Speech,
        stop: &tokio_util::sync::CancellationToken,
    ) -> Result<(), jarvis_voice::OutputError> {
        let rate = u128::from(speech.sample_rate);
        let split = usize::try_from(self.after.as_micros() * rate / 1_000_000)
            .unwrap()
            .min(speech.samples.len());
        let part = |samples: &[f32]| jarvis_voice::Speech {
            samples: samples.to_vec(),
            sample_rate: speech.sample_rate,
        };
        self.inner
            .play_part(&part(&speech.samples[..split]), stop)?;
        match self.asleep {
            Asleep::Writer(late) => std::thread::sleep(late),
            Asleep::Render(late) => self.inner.render_late(late),
        }
        self.inner
            .play_part(&part(&speech.samples[split..]), stop)?;
        self.inner.end_sentence(stop)
    }
}

fn stalling(after: Duration, asleep: Asleep) -> impl FnOnce(DeviceOutput) -> Box<dyn AudioOutput> {
    move |inner| {
        Box::new(StallingOutput {
            inner,
            after,
            asleep,
        })
    }
}

#[test]
fn a_stop_while_the_device_starves_mid_sentence_is_in_the_sentence() {
    // The playback thread writes 50 ms of a 2.1 s sentence, then sleeps
    // 1.2 s: the 20 ms buffer runs dry and the device is silent from
    // about 50 ms (0.2 s on a runner that plays it three times slower).
    // The stop falls at 0.45 s, inside the stall and a sentence still
    // under way. Read from the device's sound alone, it
    // fell in a gap (macOS CI, three times: stops 0.21 to 0.36 s into a
    // sentence, `sounding: false`).
    let trial = one_stop(
        Duration::from_millis(450),
        stalling(
            Duration::from_millis(50),
            Asleep::Writer(Duration::from_millis(1_200)),
        ),
    );
    // In the sentence, and its silence measures nothing.
    assert_eq!(trial.at, StopAt::Starved, "{trial:?}");
}

#[test]
fn the_sound_left_in_the_buffer_counts_even_when_the_device_plays_it_late() {
    // The render thread sleeps 1.2 s once 50 ms of the sentence is
    // written (about 30 ms into its sound, 0.1 s on a runner that plays
    // three times slower), so the 20 ms left in the buffer at the stop
    // (0.45 s) plays from about 1.2 s, past the 220 ms the measure once
    // slept after `tts.ended`: read then, the device's last sound was
    // before the stop and the silence 0. The stall must start before
    // the stop: triggered after 0.3 s of sound, it started after it on
    // macOS CI, and the test failed on working code.
    let trial = one_stop(
        Duration::from_millis(450),
        stalling(
            Duration::from_millis(50),
            Asleep::Render(Duration::from_millis(1_200)),
        ),
    );
    assert_eq!(trial.at, StopAt::Sound, "{trial:?}");
    // The buffer's sound ends about 0.8 s after the stop, 0 with the
    // bug; a bench thread 0.3 s late still leaves about 0.45 s, and the
    // bound sits between.
    assert!(trial.silence_ms >= 200.0, "{trial:?}");
}

#[test]
fn a_stop_in_a_gap_is_not_counted_as_sounding() {
    // One character (0.1 s) per sentence, the next one 1.5 s later:
    // the gap runs from 0.1 to 1.5 s, and the stop falls at 0.8 s,
    // 0.7 s from both ends. A loaded macOS runner plays the paced
    // device up to three times slower than real time, and a stop
    // 100 to 150 ms after the first sentence was still counted as
    // sounding (JAR-123's CI).
    let answers = [answer(&["a", "b"])];
    let engine = tone(Duration::from_millis(1_500));
    let mut plan = plan(1);
    plan.earliest = Duration::from_millis(800);
    plan.latest = plan.earliest;
    let trial = measure_stops(
        engine,
        FAKE_SAMPLE_RATE,
        &answers,
        &settings(),
        &plan,
        &clock(),
    )
    .unwrap()
    .trials[0];
    assert_eq!(trial.at, StopAt::Gap, "{trial:?}");
    assert!(trial.silence_ms.abs() < f64::EPSILON);
}

#[test]
fn stops_spread_over_the_range() {
    let (earliest, latest) = (Duration::from_millis(300), Duration::from_secs(3));
    let times: Vec<Duration> = (0..20).map(|t| stop_after(t, earliest, latest)).collect();
    assert_eq!(times[0], earliest);
    assert!(times.iter().all(|t| (earliest..latest).contains(t)));
    // Every tenth of the range holds at least one stop.
    let range = latest.saturating_sub(earliest);
    for tenth in 0..10 {
        let low = earliest + range * tenth / 10;
        let high = earliest + range * (tenth + 1) / 10;
        assert!(times.iter().any(|t| (low..high).contains(t)), "{tenth}");
    }
}

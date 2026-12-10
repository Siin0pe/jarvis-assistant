#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::super::config::{READ_EVERY, vad_settings};
use super::{Hearing, Read, quiet_limit};
use crate::echo::{EchoFilter, EchoSettings};
use crate::speech::{SpeechDetector, SpeechDetectorSettings};
use crate::stt::{
    EndpointSettings, ScriptedStt, ScriptedUtterance, ShortStep, SttEngine, SttError, Transcript,
};
use crate::vad::{Frame, Vad};

/// Speech is any frame louder than 0.05 on average.
struct Loud;

impl Vad for Loud {
    fn detect(&mut self, frame: &Frame) -> bool {
        frame.iter().map(|s| s.abs()).sum::<f32>() / 512.0 > 0.05
    }

    fn reset(&mut self) {}
}

/// The scripted recognizer, counting the samples it is given.
struct Counting {
    inner: ScriptedStt,
    accepted: Arc<AtomicUsize>,
}

impl SttEngine for Counting {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        self.accepted.fetch_add(samples.len(), Ordering::SeqCst);
        self.inner.accept(samples)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        self.inner.finish()
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        self.inner.start_short(take, lang);
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        self.inner.step_short()
    }

    fn cancel_short(&mut self) {
        self.inner.cancel_short();
    }
}

struct Rig {
    detector: SpeechDetector<Loud>,
    hearing: Hearing,
    accepted: Arc<AtomicUsize>,
    now: Instant,
}

const T0: u64 = 1_700_000_000_000;

/// The wait after speech before feeding stops is the longer of the
/// endpointer's two silences, the detector's delay, and one frame of the
/// listening loop: a value pinned from the settings, not a copy of the
/// frame length (JAR-279's sum, JAR-280's `READ_EVERY`).
#[test]
fn the_quiet_limit_is_one_frame_after_the_longest_delay() {
    let mut settings = EndpointSettings::with_detector(&vad_settings());
    // Dropping an utterance without text is the longer delay.
    settings.end_silence = Duration::from_millis(700);
    settings.silence_without_text = Duration::from_millis(1_900);
    settings.detector_silence = Duration::from_millis(400);
    settings.detector_start = Duration::from_millis(250);
    assert_eq!(
        quiet_limit(&settings),
        Duration::from_millis(1_900 + 400) + READ_EVERY
    );
    // The end of an utterance with text is: 1,800 ms plus the detector's
    // start delay, then its silence and one frame.
    settings.silence_without_text = Duration::from_millis(1_000);
    settings.end_silence = Duration::from_millis(1_800);
    assert_eq!(
        quiet_limit(&settings),
        Duration::from_millis(1_800 + 250 + 400) + READ_EVERY
    );
}

/// A rig whose recognizer says `text`: its first word 100 ms into the
/// speech (fed from 1.2 s before it), one more every 200 ms, and no end of
/// its own.
fn rig(text: &str, lang: Lang) -> Rig {
    rig_in(text, Some(lang))
}

/// [`rig`], the recognizer giving `lang`, `None` for none.
fn rig_in(text: &str, lang: Option<Lang>) -> Rig {
    rig_of(ScriptedStt::new(
        vec![ScriptedUtterance {
            text: text.to_owned(),
            lang,
            silence_before: Duration::from_millis(1_300),
        }],
        Duration::from_millis(200),
        Duration::from_secs(30),
    ))
}

/// A rig on the recognizer `inner`.
fn rig_of(inner: ScriptedStt) -> Rig {
    let accepted = Arc::new(AtomicUsize::new(0));
    let engine = Counting {
        inner,
        accepted: Arc::clone(&accepted),
    };
    let detector = SpeechDetector::new(
        Loud,
        &SpeechDetectorSettings {
            history: Duration::from_secs(23),
            pre_speech: Duration::from_millis(1_200),
        },
    )
    .unwrap();
    let settings = EndpointSettings::with_detector(&vad_settings());
    let filter = EchoFilter::new(EchoSettings::default()).unwrap();
    let hearing = Hearing::new(Box::new(engine), &settings, filter, Lang::Fr).unwrap();
    Rig {
        detector,
        hearing,
        accepted,
        now: Instant::now(),
    }
}

impl Rig {
    /// Reads one block of `parts` (milliseconds, loud or not); returns the
    /// events it gave. The wake word fires in it at the position `wake`
    /// gives from the block's first sample, in milliseconds.
    fn block(
        &mut self,
        parts: &[(usize, bool)],
        wake: Option<u64>,
        requests: bool,
    ) -> Vec<VoiceEvent> {
        let samples: Vec<f32> = parts
            .iter()
            .flat_map(|&(ms, loud)| vec![if loud { 0.3 } else { 0.0 }; ms * 16])
            .collect();
        let mut found = Vec::new();
        let mut out = Vec::new();
        let first = self.detector.history().received();
        self.detector.push(&samples, &mut found);
        if let Some(ms) = wake {
            self.hearing.wake_heard(first + ms * 16);
        }
        self.now += Duration::from_millis(32);
        let read = Read {
            samples: &samples,
            speech: &found,
            at_ms: T0,
            now: self.now,
            requests,
        };
        self.hearing.hear(&read, &self.detector, &mut out);
        out
    }

    /// Reads `ms` of speech (`loud`) or silence in 32 ms blocks; returns the
    /// events they gave.
    fn read(&mut self, ms: u64, loud: bool, requests: bool) -> Vec<VoiceEvent> {
        (0..ms / 32)
            .flat_map(|_| self.block(&[(32, loud)], None, requests))
            .collect()
    }

    /// 2 s of silence, 1 s of speech, 3 s of silence: every event.
    fn utterance(&mut self, requests: bool) -> Vec<VoiceEvent> {
        let mut events = self.read(2_000, false, requests);
        events.extend(self.read(1_000, true, requests));
        events.extend(self.read(3_000, false, requests));
        events
    }
}

fn texts(events: &[VoiceEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            VoiceEvent::Final { text, .. } => format!("final: {text}"),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_request_in_a_listening_conversation_is_final_without_a_barge_in() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    let events = rig.utterance(true);
    assert_eq!(texts(&events), ["final: attends une seconde"]);
}

#[test]
fn a_voice_over_jarvis_cuts_him_at_its_first_word_once() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing
        .said(&turn, "Il fera beau demain matin.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);

    assert_eq!(rig.read(2_000, false, false), []);
    // The first word comes 100 ms into the speech: the barge-in with it,
    // long before the end of the utterance.
    let during = rig.read(1_000, true, false);
    assert_eq!(texts(&during), ["BargeIn"]);
    // Out of a conversation, the transcript is no request (EF-25).
    assert_eq!(rig.read(3_000, false, false), []);
}

#[test]
fn jarvis_s_own_echo_neither_cuts_him_nor_asks_anything() {
    let mut rig = rig("il fait beau", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(
        &turn,
        "Il fait beau aujourd'hui à Paris.",
        Lang::Fr,
        rig.now,
    );
    rig.hearing.sounds(turn, rig.now);
    assert_eq!(rig.utterance(true), []);
}

#[test]
fn out_of_a_conversation_with_jarvis_silent_the_recognizer_is_not_fed() {
    let mut rig = rig("quelle heure est-il", Lang::Fr);
    assert_eq!(rig.utterance(false), []);
    assert_eq!(rig.accepted.load(Ordering::SeqCst), 0);
}

#[test]
fn a_turn_ended_before_its_voice_sounded_still_has_its_echo_told() {
    // « oui » alone is echo while Jarvis speaks, the user's once he is done
    // (JAR-98): the voice that starts after the turn's end counts as
    // speaking again.
    let mut rig = rig("oui", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn, "Oui, bien sûr.", Lang::Fr, rig.now);
    rig.hearing.turn_ended(&turn, rig.now);
    rig.hearing.sounds(turn, rig.now);
    assert_eq!(rig.utterance(true), []);
}

#[test]
fn once_jarvis_is_silent_his_words_said_again_are_a_request() {
    let mut rig = rig("oui", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn, "Oui, bien sûr.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn.clone(), rig.now);
    rig.hearing.silent(&turn, rig.now);
    assert_eq!(texts(&rig.utterance(true)), ["final: oui"]);
}

#[test]
fn a_released_key_ends_the_utterance_at_once() {
    let mut rig = rig("allume la lampe", Lang::Fr);
    assert_eq!(rig.read(2_000, false, true), []);
    assert_eq!(rig.read(1_000, true, true), []);
    let mut out = Vec::new();
    rig.hearing.finish(&rig.detector, T0, rig.now, &mut out);
    assert_eq!(texts(&out), ["final: allume la lampe"]);
    // Nothing more comes of the silence that follows.
    assert_eq!(rig.read(3_000, false, true), []);
}

#[test]
fn a_request_said_in_one_breath_with_the_wake_word_is_heard() {
    // « Jarvis, attends une seconde »: the gate opens 300 ms into the
    // speech, once the wake word is heard, with no new speech start.
    let mut rig = rig("attends une seconde", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(320, true, false), []);
    let mut events = rig.read(700, true, true);
    events.extend(rig.read(3_000, false, true));
    assert_eq!(texts(&events), ["final: attends une seconde"]);
}

#[test]
fn a_changed_language_is_given_to_a_transcript_that_tells_none() {
    let mut rig = rig_in("ok", None);
    rig.hearing.set_language(Lang::En);
    let events = rig.utterance(true);
    assert!(
        matches!(&events[..], [VoiceEvent::Final { lang: Lang::En, .. }]),
        "{events:?}"
    );
}

#[test]
fn a_call_heard_by_the_wake_word_sends_the_wake_then_its_request() {
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(320, true, false), []);
    rig.hearing.wake_heard(rig.detector.history().received());
    let mut events = rig.read(700, true, false);
    events.extend(rig.read(3_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: quelle heure est-il ?"]);
}

#[test]
fn a_mention_heard_by_the_wake_word_opens_nothing() {
    let mut rig = rig("Jarvis a dit qu'il pleuvrait", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(320, true, false), []);
    rig.hearing.wake_heard(rig.detector.history().received());
    let mut events = rig.read(700, true, false);
    events.extend(rig.read(3_000, false, false));
    assert_eq!(events, []);
    // Fed to be read, then forgotten: at rest again.
    let fed = rig.accepted.load(Ordering::SeqCst);
    assert!(fed > 0);
    assert_eq!(rig.utterance(false), []);
    assert_eq!(rig.accepted.load(Ordering::SeqCst), fed);
}

#[test]
fn a_call_whose_whole_speech_comes_in_one_long_block_is_still_heard() {
    // After a stall one block holds the whole utterance, longer than the
    // silence after which the recognizer stops being fed (about 2.9 s): its
    // speech is not counted as that silence.
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    let mut events = rig.block(
        &[(2_000, false), (3_000, true), (512, false)],
        Some(4_000),
        false,
    );
    events.extend(rig.read(3_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: quelle heure est-il ?"]);
}

#[test]
fn speech_ended_in_a_block_where_other_speech_starts_is_read_from_its_start() {
    // The wake word fired in the first speech, which the block ends before
    // another starts: both are one utterance, read from the first.
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(640, true, false), []);
    let mut events = rig.block(&[(64, false), (64, true)], Some(0), false);
    events.extend(rig.read(3_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: quelle heure est-il ?"]);
    let fed = rig.accepted.load(Ordering::SeqCst);
    // From the first start: 1.2 s before it, then everything since.
    assert!(fed >= (1_200 + 640 + 128) * 16, "{fed}");
}

#[test]
fn a_call_that_follows_other_speech_in_one_block_is_read_from_its_own_start() {
    // A delayed block ends 3 s of talk, then holds the call: the wake word
    // fired in the second speech, and the first is not read with it.
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(3_008, true, false), []);
    let mut events = rig.block(&[(2_016, false), (640, true)], Some(2_400), false);
    events.extend(rig.read(3_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: quelle heure est-il ?"]);
    // 1.2 s before its start, its 0.64 s and the 3 s of silence after, never
    // the 3 s of talk before.
    let fed = rig.accepted.load(Ordering::SeqCst);
    assert!(fed < (1_200 + 640 + 3_000) * 16, "{fed}");
}

#[test]
fn a_wake_word_with_no_speech_to_read_opens_nothing_later() {
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    assert_eq!(rig.block(&[(2_000, false)], Some(1_000), false), []);
    assert_eq!(rig.utterance(false), []);
    assert_eq!(rig.accepted.load(Ordering::SeqCst), 0);
}

#[test]
fn a_short_answer_decoded_past_the_silence_limit_is_still_heard() {
    // « oui » alone, with no text from the stream: its take is held 150
    // blocks (4.8 s), longer than the silence after which the recognizer
    // stops being fed (about 2.9 s), so feeding goes on until it is over.
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&["oui"])
        .holding_short(150),
    );
    let mut events = rig.read(2_000, false, true);
    // The fake detector ends speech at once, not after Silero's 500 ms of
    // silence the endpointer takes off: of 1 s of speech, the take reads
    // the first 600 ms, a short word's length.
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(10_000, false, true));
    assert_eq!(texts(&events), ["final: oui"]);
}

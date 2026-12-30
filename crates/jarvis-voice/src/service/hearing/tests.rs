use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::super::config::{READ_EVERY, quiet_limit, vad_settings};
use super::{Hearing, Read};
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
    /// The second pass's text, and how many times it was asked.
    again: Option<&'static str>,
    asked: Arc<AtomicUsize>,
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

    fn set_language(&mut self, lang: Lang) {
        self.inner.set_language(lang);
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

    fn retranscribe(&mut self, _audio: &[f32], _lang: Lang) -> Option<String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.again.map(str::to_owned)
    }
}

struct Rig {
    detector: SpeechDetector<Loud>,
    hearing: Hearing,
    accepted: Arc<AtomicUsize>,
    asked: Arc<AtomicUsize>,
    now: Instant,
    /// Jarvis's name is listened for (`Read::names`).
    names: bool,
}

mod at_rest;
mod over_voice;
mod second_pass;
mod silent_turn;

const T0: u64 = 1_700_000_000_000;

/// The wait after speech before feeding stops is the longest of
/// the endpointer's silences, the detector's delay, and one frame of the
/// listening loop: a value pinned from the settings, not a copy of the
/// frame length (the sum, and `READ_EVERY`).
#[test]
fn the_quiet_limit_is_one_frame_after_the_longest_delay() {
    let mut settings = EndpointSettings::with_detector(&vad_settings());
    // Dropping an utterance without text is the longer delay.
    settings.end_silence = Duration::from_millis(700);
    settings.unfinished_silence = Duration::from_millis(800);
    settings.silence_without_text = Duration::from_millis(1_900);
    settings.detector_silence = Duration::from_millis(400);
    settings.detector_start = Duration::from_millis(250);
    assert_eq!(
        quiet_limit(&settings),
        Duration::from_millis(1_900 + 400) + READ_EVERY
    );
    // The end of an unfinished text is: 1,800 ms plus the detector's
    // start delay, then its silence and one frame.
    settings.silence_without_text = Duration::from_millis(1_000);
    settings.unfinished_silence = Duration::from_millis(1_800);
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
    rig_again(inner, None)
}

/// A rig on `inner`, whose second pass writes `again`.
fn rig_again(inner: ScriptedStt, again: Option<&'static str>) -> Rig {
    let accepted = Arc::new(AtomicUsize::new(0));
    let asked = Arc::new(AtomicUsize::new(0));
    let engine = Counting {
        inner,
        accepted: Arc::clone(&accepted),
        again,
        asked: Arc::clone(&asked),
    };
    let detector = SpeechDetector::new(
        Loud,
        &SpeechDetectorSettings {
            history: Duration::from_secs(23),
            pre_speech: Duration::from_millis(1_200),
        },
    );
    let settings = EndpointSettings::with_detector(&vad_settings());
    let filter = EchoFilter::new(EchoSettings::default());
    let hearing = Hearing::new(Box::new(engine), &settings, filter, Lang::Fr).unwrap();
    Rig {
        detector,
        hearing,
        accepted,
        asked,
        now: Instant::now(),
        names: false,
    }
}

impl Rig {
    /// Reads one block of `parts` (milliseconds, loud or not); returns the
    /// events it gave.
    fn block(&mut self, parts: &[(usize, bool)], requests: bool) -> Vec<VoiceEvent> {
        let samples: Vec<f32> = parts
            .iter()
            .flat_map(|&(ms, loud)| vec![if loud { 0.3 } else { 0.0 }; ms * 16])
            .collect();
        let mut found = Vec::new();
        let mut out = Vec::new();
        self.detector.push(&samples, &mut found);
        self.now += Duration::from_millis(32);
        let read = Read {
            samples: &samples,
            speech: &found,
            at_ms: T0,
            now: self.now,
            requests,
            names: self.names,
        };
        self.hearing.hear(&read, &self.detector, &mut out);
        out
    }

    /// Reads `ms` of speech (`loud`) or silence in 32 ms blocks; returns the
    /// events they gave.
    fn read(&mut self, ms: u64, loud: bool, requests: bool) -> Vec<VoiceEvent> {
        (0..ms / 32)
            .flat_map(|_| self.block(&[(32, loud)], requests))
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

/// How long a second of speech lasts in `voice.final`: 31 blocks of 32 ms,
/// 250 ms more for the delay of a start and 500 ms less for that of an end,
/// which [`Loud`] does not have.
const SPOKEN_MS: u64 = 31 * 32 + 250 - 500;

/// How long the speech of each `voice.final` lasted, by its start and end.
fn speech_ms(events: &[VoiceEvent]) -> Vec<Option<u64>> {
    events
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::Final {
                speech_start_ms,
                speech_end_ms,
                ..
            } => Some(speech_start_ms.map(|start| speech_end_ms.get() - start.get())),
            _ => None,
        })
        .collect()
}

fn texts(events: &[VoiceEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::Final { text, .. } => Some(format!("final: {text}")),
            VoiceEvent::Partial { .. } => None,
            other => Some(format!("{other:?}")),
        })
        .collect()
}

fn partials(events: &[VoiceEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::Partial { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_request_in_a_listening_conversation_is_final_without_a_barge_in() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    let events = rig.utterance(true);
    assert_eq!(texts(&events), ["final: attends une seconde"]);
    assert_eq!(speech_ms(&events), [Some(SPOKEN_MS)]);
}

#[test]
fn a_stop_over_jarvis_cuts_him_at_its_first_word_once() {
    let mut rig = rig("stop", Lang::Fr);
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
fn another_voice_over_jarvis_does_not_cut_him_before_the_model() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing
        .said(&turn, "Il fera beau demain matin.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);

    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(1_000, true, false), []);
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
    // « oui » alone is echo while Jarvis speaks, the user's once he is done:
    // the voice that starts after the turn's end counts as
    // speaking again.
    let mut rig = rig("oui", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn, "Oui, bien sûr.", Lang::Fr, rig.now);
    rig.hearing.turn_ended(&turn, rig.now);
    rig.hearing.sounds(turn, rig.now);
    assert_eq!(rig.utterance(true), []);
}

#[test]
fn a_question_ended_behind_the_turns_words_leaves_him_speaking() {
    // A card's question is ended as soon as it is handed over, while the
    // turn's own words still sound: « oui » alone is his echo until both are
    // over, whether the question sounds or not.
    let heard_after = |steps: &[fn(&mut Rig, &TurnId, &TurnId)]| {
        let (turn, question) = (TurnId::new("t1"), TurnId::new("q1"));
        let mut rig = rig("oui", Lang::Fr);
        rig.hearing
            .said(&turn, "Oui, je regarde.", Lang::Fr, rig.now);
        rig.hearing.sounds(turn.clone(), rig.now);
        let asked = "Je vais le supprimer, je le fais ?";
        rig.hearing.said(&question, asked, Lang::Fr, rig.now);
        rig.hearing.turn_ended(&question, rig.now);
        for step in steps {
            step(&mut rig, &turn, &question);
        }
        texts(&rig.utterance(true))
    };
    let turn_over = |rig: &mut Rig, turn: &TurnId, _: &TurnId| rig.hearing.silent(turn, rig.now);
    let question_sounds =
        |rig: &mut Rig, _: &TurnId, asked: &TurnId| rig.hearing.sounds(asked.clone(), rig.now);
    let question_over =
        |rig: &mut Rig, _: &TurnId, asked: &TurnId| rig.hearing.silent(asked, rig.now);
    assert!(heard_after(&[]).is_empty(), "the turn's words sound");
    assert_eq!(heard_after(&[turn_over, question_sounds]), [""; 0]);
    assert_eq!(
        heard_after(&[turn_over, question_sounds, question_over]),
        ["final: oui"]
    );
    assert_eq!(heard_after(&[turn_over, question_over]), ["final: oui"]);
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
    let during = rig.read(1_000, true, true);
    assert!(texts(&during).is_empty(), "{during:?}");
    assert!(!partials(&during).is_empty(), "{during:?}");
    let mut out = Vec::new();
    rig.hearing.finish(&rig.detector, T0, rig.now, &mut out);
    assert_eq!(texts(&out), ["final: allume la lampe"]);
    // Nothing more comes of the silence that follows.
    assert_eq!(rig.read(3_000, false, true), []);
}

/// The key pressed again just after a release: the end of the first request
/// is not read again with the second, whose start reaches 1.2 s back.
#[test]
fn a_request_right_after_a_released_key_starts_at_the_release() {
    let mut rig = rig("allume la lampe", Lang::Fr);
    rig.read(2_000, false, true);
    rig.read(1_024, true, true);
    rig.detector.finish();
    let mut out = Vec::new();
    rig.hearing.finish(&rig.detector, T0, rig.now, &mut out);
    assert_eq!(texts(&out), ["final: allume la lampe"]);
    let released = rig.detector.history().received();
    let before = rig.accepted.load(Ordering::SeqCst);

    rig.read(320, false, true);
    rig.read(320, true, true);
    let since = rig.detector.history().received() - released;
    // All that came since the release, and nothing before it.
    assert_eq!((rig.accepted.load(Ordering::SeqCst) - before) as u64, since);
}

#[test]
fn a_request_under_way_when_the_gate_opens_is_heard() {
    // The push-to-talk key pressed 300 ms into the speech: no new speech
    // start, the speech under way is read from its start.
    let mut rig = rig("attends une seconde", Lang::Fr);
    assert_eq!(rig.read(2_000, false, false), []);
    assert_eq!(rig.read(320, true, false), []);
    let mut events = rig.read(700, true, true);
    events.extend(rig.read(3_000, false, true));
    assert_eq!(texts(&events), ["final: attends une seconde"]);
}

#[test]
fn a_changed_language_reaches_the_final_whatever_the_model_tags() {
    let mut rig = rig_in("stop", Some(Lang::Fr));
    rig.hearing.set_language(Lang::En);
    let events = rig.utterance(true);
    let mut finals = events.iter().filter_map(|event| match event {
        VoiceEvent::Final { lang, .. } => Some(*lang),
        _ => None,
    });
    assert_eq!(finals.next(), Some(Lang::En), "{events:?}");
    assert_eq!(finals.next(), None, "{events:?}");
}

#[test]
fn the_partial_text_grows_while_the_request_is_spoken() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    let events = rig.utterance(true);
    let shown = partials(&events);
    assert!(shown.len() >= 2, "{shown:?}");
    assert_eq!(shown.first().map(String::as_str), Some("attends"));
    assert_eq!(
        shown.last().map(String::as_str),
        Some("attends une seconde")
    );
    assert!(shown.windows(2).all(|pair| pair[0] != pair[1]), "{shown:?}");
    assert_eq!(texts(&events), ["final: attends une seconde"]);
}

#[test]
fn no_partial_at_rest_even_for_a_call() {
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    rig.names = true;
    let events = rig.utterance(false);
    assert_eq!(partials(&events), Vec::<String>::new(), "{events:?}");
    assert_eq!(
        texts(&events),
        ["Wake", "final: Jarvis, quelle heure est-il ?"]
    );
}

#[test]
fn jarvis_s_echo_shows_no_partial() {
    let mut rig = rig("il fait beau", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(
        &turn,
        "Il fait beau aujourd'hui à Paris.",
        Lang::Fr,
        rig.now,
    );
    rig.hearing.sounds(turn, rig.now);
    let events = rig.utterance(true);
    assert_eq!(partials(&events), Vec::<String>::new(), "{events:?}");
    assert_eq!(events, []);
}

#[test]
fn a_partial_comes_once_the_user_cuts_jarvis() {
    let mut rig = rig("stop", Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing
        .said(&turn, "Il fera beau demain matin.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);
    let events = rig.read(2_000, false, true);
    assert_eq!(events, []);
    let mut during = rig.read(1_000, true, true);
    during.extend(rig.read(3_000, false, true));
    let shown = partials(&during);
    assert!(
        shown.first().is_some_and(|text| text.starts_with("stop")),
        "{during:?}"
    );
    assert_eq!(texts(&during)[0], "BargeIn");
}

#[test]
fn a_partial_is_empty_when_the_utterance_is_abandoned() {
    let mut rig = rig("attends une seconde", Lang::Fr);
    assert_eq!(rig.read(2_000, false, true), []);
    let during = rig.read(1_000, true, true);
    assert!(!partials(&during).is_empty(), "{during:?}");
    let mut out = Vec::new();
    rig.hearing.drop_utterance(&mut out);
    assert_eq!(
        out,
        [VoiceEvent::Partial {
            text: String::new()
        }]
    );
}

#[test]
fn a_short_answer_decoded_past_the_silence_limit_is_still_heard() {
    // A short word alone, with no text from the stream: its take is held 150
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

#[test]
fn a_short_word_other_than_yes_is_passed_as_heard_while_a_card_waits() {
    // The question ended, its card waits: the short take says « Ouais. »,
    // which goes as heard, never rewritten to « oui ».
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&["Ouais."]),
    );
    let question = TurnId::new("q1");
    rig.hearing.said(
        &question,
        "Je vais supprimer le fichier, je le fais ?",
        Lang::Fr,
        rig.now,
    );
    rig.hearing.sounds(question.clone(), rig.now);
    rig.hearing.silent(&question, rig.now);
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(10_000, false, true));
    assert_eq!(texts(&events), ["final: Ouais."]);
}

#[test]
fn a_short_word_over_jarvis_is_passed_for_the_model() {
    // A word said alone over his voice, with no text from the stream, is
    // passed as heard; it cuts nothing.
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&["Lundi."]),
    );
    let turn = TurnId::new("t1");
    rig.hearing
        .said(&turn, "Il fera beau demain matin.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(10_000, false, true));
    assert_eq!(texts(&events), ["final: Lundi."]);
}

/// A rig whose stream hears nothing and whose short take, held 150 blocks
/// (4.8 s), reads « Stop ! » while turn `t1` sounds.
fn stop_read_slowly() -> (Rig, Vec<VoiceEvent>) {
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&["Stop !"])
        .holding_short(150),
    );
    let turn = TurnId::new("t1");
    rig.hearing
        .said(&turn, "Il fera beau demain matin.", Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(1_000, true, true));
    (rig, events)
}

#[test]
fn a_stop_read_slowly_cuts_the_answer_it_was_said_over() {
    let (mut rig, mut events) = stop_read_slowly();
    events.extend(rig.read(10_000, false, true));
    assert_eq!(texts(&events), ["BargeIn", "final: Stop !"]);
}

#[test]
fn a_stop_read_once_the_next_answer_sounds_never_cuts_it() {
    let (mut rig, mut events) = stop_read_slowly();
    // The first answer stopped, the next one sounds while the take goes
    // on.
    let first = TurnId::new("t1");
    let next = TurnId::new("t2");
    rig.hearing.silent(&first, rig.now);
    rig.hearing
        .said(&next, "Il est midi et quart.", Lang::Fr, rig.now);
    rig.hearing.sounds(next, rig.now);
    events.extend(rig.read(10_000, false, true));
    assert_eq!(texts(&events), ["final: Stop !"]);
}

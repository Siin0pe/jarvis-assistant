use std::ops::Range;
use std::time::Duration;

use jarvis_protocol::{Lang, VoiceEvent};

use super::{Block, EndpointSettings, Endpointer};
use crate::silero::SileroVadSettings;
use crate::speech::SpeechEvent;
use crate::stt::{ScriptedStt, ScriptedUtterance, SttError};
use crate::vad::SAMPLE_RATE;

/// The injected clock's time at position 0: a fixed instant, never the
/// machine's.
pub(super) const T0: u64 = 1_700_000_000_000;
/// Samples in a millisecond.
pub(super) const MS: u64 = 16;
const _: () = assert!(SAMPLE_RATE == 16_000, "MS counts samples at 16 kHz");
/// The listening thread's blocks: 10 ms, so every instant of the tests
/// falls on a block's end.
const BLOCK_MS: u64 = 10;

pub(super) fn utterance(
    text: &str,
    lang: Option<Lang>,
    silence_before_ms: u64,
) -> ScriptedUtterance {
    ScriptedUtterance {
        text: text.to_owned(),
        lang,
        silence_before: Duration::from_millis(silence_before_ms),
    }
}

/// A recognizer giving a word every `word_ms`, whose own end of utterance
/// comes `end_ms` after the last word.
pub(super) fn engine(script: Vec<ScriptedUtterance>, word_ms: u64, end_ms: u64) -> ScriptedStt {
    ScriptedStt::new(
        script,
        Duration::from_millis(word_ms),
        Duration::from_millis(end_ms),
    )
}

/// ADR-0033's detector settings.
pub(super) fn settings() -> EndpointSettings {
    EndpointSettings::with_detector(&SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    })
}

pub(super) fn endpointer(engine: ScriptedStt, lang: Lang) -> Endpointer<ScriptedStt> {
    Endpointer::new(engine, &settings(), lang).unwrap()
}

/// Speech that begins at `ms`: the detector notices it 250 ms later
/// (`min_speech`) and reports it then, reaching 1.2 s back (`pre_speech`).
pub(super) fn start(ms: u64) -> (u64, SpeechEvent) {
    let detected = ms + 250;
    (
        detected,
        SpeechEvent::Start {
            from: detected.saturating_sub(1_200) * MS,
            detected_at: detected * MS,
        },
    )
}

/// The detector reports an end at `ms`, 500 ms after the speech ended.
pub(super) fn end(ms: u64) -> (u64, SpeechEvent) {
    (ms, SpeechEvent::End { at: ms * MS })
}

/// Feeds `total_ms` of audio in 10 ms blocks, each read at `T0` plus its
/// end, with the detector's `events` in the block holding their position;
/// returns each `voice.final` with the end of the block that gave it, in ms.
pub(super) fn run(
    endpointer: &mut Endpointer<ScriptedStt>,
    from_ms: u64,
    total_ms: u64,
    events: &[(u64, SpeechEvent)],
) -> Vec<(u64, VoiceEvent)> {
    finals(feed(endpointer, from_ms, total_ms, (0, 0), events))
}

/// Feeds blocks from `from_ms` for `total_ms`, a loud tone between the
/// times of `loud_ms` and silence elsewhere, with the speech `events` at
/// their times; what each block gave, with its end.
pub(super) fn feed(
    endpointer: &mut Endpointer<ScriptedStt>,
    from_ms: u64,
    total_ms: u64,
    loud_ms: (u64, u64),
    events: &[(u64, SpeechEvent)],
) -> Vec<(u64, Result<Option<VoiceEvent>, SttError>)> {
    let block_len = usize::try_from(BLOCK_MS * MS).unwrap();
    let mut out = Vec::new();
    let mut block_end = from_ms;
    while block_end < from_ms + total_ms {
        let block_start = block_end;
        block_end += BLOCK_MS;
        let level = if (loud_ms.0..loud_ms.1).contains(&block_start) {
            0.3
        } else {
            0.0
        };
        let samples: Vec<f32> = (0..block_len)
            .map(|i| if i % 2 == 0 { level } else { -level })
            .collect();
        let speech: Vec<SpeechEvent> = events
            .iter()
            .filter(|(at, _)| (block_start..block_end).contains(at))
            .map(|&(_, event)| event)
            .collect();
        let block = Block {
            samples: &samples,
            speech: &speech,
            end: block_end * MS,
            read_at_ms: T0 + block_end,
        };
        out.push((block_end, endpointer.accept(&block)));
    }
    out
}

/// The events of [`feed`]'s blocks, which must all have succeeded.
pub(super) fn finals(
    results: Vec<(u64, Result<Option<VoiceEvent>, SttError>)>,
) -> Vec<(u64, VoiceEvent)> {
    results
        .into_iter()
        .filter_map(|(at, result)| result.unwrap().map(|event| (at, event)))
        .collect()
}

pub(super) fn fin(text: &str, lang: Lang, speech: Range<u64>) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.to_owned(),
        lang,
        speech_start_ms: Some(jarvis_protocol::Timestamp::new(T0 + speech.start)),
        speech_end_ms: jarvis_protocol::Timestamp::new(T0 + speech.end),
    }
}

#[test]
fn the_utterance_ends_800_ms_after_the_speech_with_its_exact_end() {
    // Words at 0.5, 0.8 and 1.1 s; the recognizer's own end would come
    // 10 s later, so the endpointer ends it and flushes the text.
    let stt = engine(
        vec![utterance("mets un minuteur", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    // The detector reports the end at 2 s: the speech ended at 1.5 s.
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(2_000)]);
    // 1.5 s + 800 ms, + 250 ms for a start the detector would not have
    // reported yet: not one block earlier.
    assert_eq!(
        finals,
        [(2_550, fin("mets un minuteur", Lang::Fr, 400..1_500))]
    );
}

#[test]
fn a_short_pause_in_the_middle_does_not_end_the_utterance() {
    let stt = engine(
        vec![utterance(
            "quelle heure est-il à Tokyo",
            Some(Lang::Fr),
            500,
        )],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    // Speech ends at 1.1 s and starts again at 1.85 s, 750 ms later; the
    // detector reports it at 2.1 s, past 1.1 s + 800 ms. Then it ends at
    // 2.2 s.
    let events = [start(400), end(1_600), start(1_850), end(2_700)];
    let finals = run(&mut endpointer, 0, 5_000, &events);
    assert_eq!(
        finals,
        [(
            3_250,
            fin("quelle heure est-il à Tokyo", Lang::Fr, 400..2_200)
        )]
    );
}

#[test]
fn segments_the_recognizer_ends_in_a_pause_make_one_utterance() {
    // The recognizer ends a segment 400 ms after « minuteur » (at 1.8 s);
    // the user goes on at 2 s.
    let stt = engine(
        vec![
            utterance("mets un minuteur", None, 500),
            utterance("de cinq minutes", None, 200),
        ],
        300,
        400,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let events = [start(400), end(1_900), start(1_950), end(3_400)];
    let finals = run(&mut endpointer, 0, 5_000, &events);
    assert_eq!(
        finals,
        [(
            3_950,
            fin("mets un minuteur de cinq minutes", Lang::Fr, 400..2_900)
        )]
    );
}

#[test]
fn a_short_ambiguous_word_stays_in_the_language_of_the_settings() {
    // « stop » is a word of several languages: the engine transcribes in
    // the user's, and the final carries it, whatever tag the model wrote.
    let stt = engine(vec![utterance("stop", Some(Lang::En), 500)], 300, 10_000);
    let mut endpointer = endpointer(stt, Lang::Fr);
    assert_eq!(endpointer.engine().lang(), Some(Lang::Fr));
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(1_300)]);
    assert_eq!(finals, [(1_850, fin("stop", Lang::Fr, 400..800))]);
}

#[test]
fn a_language_change_reaches_the_engine_and_the_next_final() {
    let stt = engine(vec![utterance("stop", Some(Lang::Fr), 500)], 300, 10_000);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.set_language(Lang::En);
    assert_eq!(endpointer.engine().lang(), Some(Lang::En));
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(1_300)]);
    assert_eq!(finals, [(1_850, fin("stop", Lang::En, 400..800))]);
}

#[test]
fn an_utterance_too_long_is_sent_as_it_is_at_20_s() {
    // A word every second from the first sample, for 30 s, without a pause.
    let text: Vec<String> = (1..=30).map(|n| format!("mot{n}")).collect();
    let stt = engine(
        vec![utterance(&text.join(" "), Some(Lang::Fr), 0)],
        1_000,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let finals = run(&mut endpointer, 0, 25_000, &[start(0)]);
    // Words at 0 s to 20 s: 21 of them, cut at 20 s, still speaking.
    assert_eq!(
        finals,
        [(20_000, fin(&text[..21].join(" "), Lang::Fr, 0..20_000))]
    );
}

#[test]
fn a_noise_without_text_is_dropped_and_the_recognizer_keeps_its_audio() {
    // The recognizer hears a word at 2.6 s, which the detector notices only
    // at 2.75 s: after the noise is dropped at 2.5 s.
    let stt = engine(
        vec![utterance("éteins", Some(Lang::Fr), 2_600)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    // A cough: speech from 0.1 s to 0.1 s, reported at 0.6 s; dropped
    // 2.4 s later, at 2.5 s.
    let events = [start(100), end(600), start(2_500), end(3_400)];
    let finals = run(&mut endpointer, 0, 5_000, &events);
    // A reset at 2.5 s would have dropped the request's start.
    assert_eq!(endpointer.engine().resets(), 0);
    assert_eq!(finals, [(3_950, fin("éteins", Lang::Fr, 2_500..2_900))]);
}

#[test]
fn a_text_that_stops_on_a_hesitation_waits_2_s_and_what_follows_joins_it() {
    // « mets un minuteur de euh », its speech over at 1.8 s; the recognizer
    // ends a segment there, and the user goes on 1.6 s later, past the
    // 800 ms.
    let stt = engine(
        vec![
            utterance("mets un minuteur de euh", Some(Lang::Fr), 500),
            utterance("dix minutes", Some(Lang::Fr), 1_000),
        ],
        300,
        800,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let events = [start(400), end(2_300), start(3_400), end(4_900)];
    let finals = run(&mut endpointer, 0, 8_000, &events);
    assert_eq!(
        finals,
        [(
            5_450,
            fin("mets un minuteur de euh dix minutes", Lang::Fr, 400..4_400)
        )]
    );
}

#[test]
fn an_unfinished_text_with_nothing_after_it_ends_after_2_s() {
    let stt = engine(
        vec![utterance("ouvre le dossier de", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(1_300)]);
    // 800 ms + 2 s, and the detector's 250 ms.
    assert_eq!(
        finals,
        [(3_050, fin("ouvre le dossier de", Lang::Fr, 400..800))]
    );
}

#[test]
fn an_order_with_its_pronoun_ends_as_soon_as_any_finished_text() {
    // « oui » and « supprime le » in one piece, or in two.
    let whole = vec![utterance("oui supprime le", Some(Lang::Fr), 500)];
    let pieces = vec![
        utterance("oui", Some(Lang::Fr), 500),
        utterance("supprime le", Some(Lang::Fr), 50),
    ];
    let alone = vec![utterance("ouvre le", Some(Lang::Fr), 500)];
    for (script, end_ms, text) in [
        (whole, 10_000, "oui supprime le"),
        (pieces, 50, "oui supprime le"),
        (alone, 10_000, "ouvre le"),
    ] {
        let mut endpointer = endpointer(engine(script, 100, end_ms), Lang::Fr);
        let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(1_600)]);
        assert_eq!(finals, [(2_150, fin(text, Lang::Fr, 400..1_100))]);
    }
}

#[test]
fn a_word_that_comes_late_and_finishes_the_text_ends_it_at_once() {
    // At 1.85 s the text stops on « mon », and « salon » comes at 2 s from
    // audio already heard (the recognizer's chunk).
    let stt = engine(
        vec![utterance("éteins mon salon", Some(Lang::Fr), 500)],
        750,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(1_300)]);
    assert_eq!(
        finals,
        [(2_000, fin("éteins mon salon", Lang::Fr, 400..800))]
    );
}

#[test]
fn a_released_key_ends_an_unfinished_text_at_once() {
    let stt = engine(
        vec![utterance("ouvre le dossier de", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    assert_eq!(run(&mut endpointer, 0, 1_500, &[start(400)]), []);
    let last = endpointer.finish(1_500 * MS, T0 + 1_500).unwrap();
    assert_eq!(last, Some(fin("ouvre le dossier de", Lang::Fr, 400..1_500)));
}

#[test]
fn a_reset_drops_the_utterance_under_way() {
    let stt = engine(
        vec![
            utterance("mets un minuteur", Some(Lang::Fr), 500),
            utterance("quelle heure", Some(Lang::Fr), 500),
        ],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    // « mets un » heard, then the listening loop stops feeding.
    assert_eq!(run(&mut endpointer, 0, 900, &[start(400)]), []);
    endpointer.reset();
    assert_eq!(endpointer.engine().resets(), 1);
    // A minute later, a new request: only its words, its own end.
    let finals = run(
        &mut endpointer,
        60_000,
        3_000,
        &[start(60_400), end(61_600)],
    );
    assert_eq!(
        finals,
        [(62_150, fin("quelle heure", Lang::Fr, 60_400..61_100))]
    );
}

#[test]
fn the_next_utterance_starts_afresh_after_a_final() {
    let stt = engine(
        vec![
            utterance("stop", Some(Lang::En), 500),
            utterance("merci", Some(Lang::Fr), 2_000),
        ],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let events = [start(400), end(1_300), start(3_500), end(4_300)];
    let finals = run(&mut endpointer, 0, 6_000, &events);
    assert_eq!(
        finals,
        [
            (1_850, fin("stop", Lang::Fr, 400..800)),
            (4_850, fin("merci", Lang::Fr, 3_500..3_800)),
        ]
    );
}

#[test]
fn settings_out_of_range_are_refused() {
    let cases = [
        EndpointSettings {
            end_silence: Duration::ZERO,
            ..settings()
        },
        EndpointSettings {
            max_utterance: Duration::from_secs(2),
            ..settings()
        },
        EndpointSettings {
            unfinished_silence: Duration::from_millis(799),
            ..settings()
        },
        // A sum of durations that overflows: an error, never a panic.
        EndpointSettings {
            end_silence: Duration::from_secs(u64::MAX / 2),
            unfinished_silence: Duration::from_secs(u64::MAX / 2),
            max_utterance: Duration::MAX,
            detector_start: Duration::from_secs(u64::MAX / 2 + 1),
            ..settings()
        },
    ];
    for case in cases {
        let error = Endpointer::new(engine(Vec::new(), 300, 800), &case, Lang::Fr).unwrap_err();
        assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
    }
}

#[test]
fn the_text_heard_so_far_is_read_while_the_utterance_goes_on() {
    // Words every 300 ms from 0.5 s: two words by 0.85 s, no end yet.
    let stt = engine(
        vec![utterance("attends une seconde", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    assert_eq!(
        (endpointer.heard_at(), endpointer.heard()),
        (None, String::new())
    );
    let finals = run(&mut endpointer, 0, 850, &[start(400)]);
    assert_eq!(finals, []);
    assert_eq!(endpointer.heard(), "attends une");
    // The text last changed on the block that gave the second word.
    assert_eq!(endpointer.heard_at(), Some(800 * MS));
    endpointer.reset();
    assert_eq!(endpointer.heard_at(), None);
}

#[test]
fn a_released_key_closes_the_utterance_where_the_audio_stopped() {
    let stt = engine(
        vec![utterance("allume la lampe", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    // The key is released at 1.2 s, long before the recognizer's own end.
    assert_eq!(run(&mut endpointer, 0, 1_200, &[start(400)]), []);
    let closed = endpointer.finish(1_200 * MS, T0 + 1_200).unwrap();
    assert_eq!(closed, Some(fin("allume la lampe", Lang::Fr, 400..1_200)));
    // Nothing is left, and audio without speech gives nothing.
    assert_eq!(endpointer.heard(), "");
    assert_eq!(run(&mut endpointer, 1_200, 300, &[]), []);
    assert_eq!(endpointer.finish(1_500 * MS, T0 + 1_500).unwrap(), None);
}

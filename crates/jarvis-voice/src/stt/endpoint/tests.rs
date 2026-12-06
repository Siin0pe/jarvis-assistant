use std::time::Duration;

use jarvis_protocol::{Lang, VoiceEvent};

use super::{Block, EndpointSettings, Endpointer};
use crate::answer::JarvisVoice;
use crate::silero::SileroVadSettings;
use crate::speech::SpeechEvent;
use crate::stt::{ScriptedStt, ScriptedUtterance, SttError};
use crate::vad::SAMPLE_RATE;

/// The injected clock's time at position 0: a fixed instant, never the
/// machine's.
const T0: u64 = 1_700_000_000_000;
/// Samples in a millisecond.
const MS: u64 = 16;
const _: () = assert!(SAMPLE_RATE == 16_000, "MS counts samples at 16 kHz");
/// The listening thread's blocks: 10 ms, so every instant of the tests
/// falls on a block's end.
const BLOCK_MS: u64 = 10;

fn utterance(text: &str, lang: Option<Lang>, silence_before_ms: u64) -> ScriptedUtterance {
    ScriptedUtterance {
        text: text.to_owned(),
        lang,
        silence_before: Duration::from_millis(silence_before_ms),
    }
}

/// A recognizer giving a word every `word_ms`, whose own end of utterance
/// comes `end_ms` after the last word.
fn engine(script: Vec<ScriptedUtterance>, word_ms: u64, end_ms: u64) -> ScriptedStt {
    ScriptedStt::new(
        script,
        Duration::from_millis(word_ms),
        Duration::from_millis(end_ms),
    )
}

/// ADR-0033's detector settings.
fn settings() -> EndpointSettings {
    EndpointSettings::with_detector(&SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    })
}

fn endpointer(engine: ScriptedStt, fallback: Lang) -> Endpointer<ScriptedStt> {
    Endpointer::new(engine, &settings(), fallback).unwrap()
}

/// Speech that begins at `ms`: the detector notices it 250 ms later
/// (`min_speech`) and reports it then, reaching 1.2 s back (`pre_speech`).
fn start(ms: u64) -> (u64, SpeechEvent) {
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
fn end(ms: u64) -> (u64, SpeechEvent) {
    (ms, SpeechEvent::End { at: ms * MS })
}

/// Feeds `total_ms` of audio in 10 ms blocks, each read at `T0` plus its
/// end, with the detector's `events` in the block holding their position;
/// returns each `voice.final` with the end of the block that gave it, in ms.
fn run(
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
fn feed(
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
fn finals(results: Vec<(u64, Result<Option<VoiceEvent>, SttError>)>) -> Vec<(u64, VoiceEvent)> {
    results
        .into_iter()
        .filter_map(|(at, result)| result.unwrap().map(|event| (at, event)))
        .collect()
}

fn fin(text: &str, lang: Lang, speech_end_ms: u64) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.to_owned(),
        lang,
        speech_end_ms: T0 + speech_end_ms,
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
    let mut endpointer = endpointer(stt, Lang::En);
    // The detector reports the end at 2 s: the speech ended at 1.5 s.
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(2_000)]);
    // 1.5 s + 800 ms, + 250 ms for a start the detector would not have
    // reported yet: not one block earlier.
    assert_eq!(
        finals,
        [(2_550, fin("mets un minuteur", Lang::Fr, 1_500))],
        "the language the model gives wins over the fallback"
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
        [(3_250, fin("quelle heure est-il à Tokyo", Lang::Fr, 2_200))]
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
    let mut endpointer = endpointer(stt, Lang::En);
    let events = [start(400), end(1_900), start(1_950), end(3_400)];
    let finals = run(&mut endpointer, 0, 5_000, &events);
    assert_eq!(
        finals,
        [(
            3_950,
            fin("mets un minuteur de cinq minutes", Lang::Fr, 2_900)
        )],
        "French found in the text, though the fallback is English"
    );
}

#[test]
fn the_language_is_found_in_the_text_when_the_model_gives_none() {
    let stt = engine(
        vec![utterance("what time is it in Tokyo", None, 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::Fr);
    let finals = run(&mut endpointer, 0, 5_000, &[start(400), end(2_500)]);
    assert_eq!(
        finals,
        [(3_050, fin("what time is it in Tokyo", Lang::En, 2_000))]
    );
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
        [(20_000, fin(&text[..21].join(" "), Lang::Fr, 20_000))]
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
    assert_eq!(finals, [(3_950, fin("éteins", Lang::Fr, 2_900))]);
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
    assert_eq!(finals, [(62_150, fin("quelle heure", Lang::Fr, 61_100))]);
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
            (1_850, fin("stop", Lang::En, 800)),
            (4_850, fin("merci", Lang::Fr, 3_800)),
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
            max_utterance: Duration::from_millis(800),
            ..settings()
        },
    ];
    for case in cases {
        let error = Endpointer::new(engine(Vec::new(), 300, 800), &case, Lang::Fr).unwrap_err();
        assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
    }
}

/// Feeds `total_ms` of audio in 10 ms blocks, a loud tone from `word_ms.0`
/// to `word_ms.1` and silence elsewhere, as [`run`] does.
fn run_word(
    endpointer: &mut Endpointer<ScriptedStt>,
    total_ms: u64,
    word_ms: (u64, u64),
    events: &[(u64, SpeechEvent)],
) -> Vec<(u64, VoiceEvent)> {
    finals(feed(endpointer, 0, total_ms, word_ms, events))
}

/// A recognizer that gives no text for any audio, and hears `short` in the
/// takes transcribed on their own.
fn silent_engine(short: &[&str]) -> ScriptedStt {
    engine(Vec::new(), 300, 800).hearing_short(short)
}

/// « oui » said from 1 s to 1.3 s: the detector reports its start at 1.25 s
/// and its end at 1.8 s.
const OUI: (u64, u64) = (1_000, 1_300);

fn oui_events() -> [(u64, SpeechEvent); 2] {
    [start(OUI.0), end(OUI.1 + 500)]
}

#[test]
fn a_short_answer_without_text_gives_its_final_at_the_end_of_speech() {
    let mut endpointer = endpointer(silent_engine(&["Ouais."]), Lang::Fr);
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    let finals = run_word(&mut endpointer, 5_000, OUI, &oui_events());
    // When an utterance with text would end (800 ms + 250 ms after the
    // speech), with the speech's end, in the user's language; and nothing
    // more once the recognizer's own silence passes.
    assert_eq!(finals, [(2_350, fin("oui", Lang::Fr, 1_300))]);
    // The word and its 100 ms margins, transcribed once; the stream that
    // held it dropped, so its text cannot come as a second final.
    assert_eq!(
        endpointer.engine().short_takes(),
        [usize::try_from(500 * MS).unwrap()]
    );
    assert_eq!(endpointer.engine().resets(), 1);
    // Heard in the user's language, which the final carries.
    assert_eq!(endpointer.engine().short_langs(), [Lang::Fr]);
}

#[test]
fn while_jarvis_speaks_only_stop_gives_a_final() {
    let mut endpointer = endpointer(silent_engine(&["oui", "Stop !"]), Lang::En);
    endpointer.recover_short_answers(Some(JarvisVoice::Speaking));
    assert_eq!(run_word(&mut endpointer, 3_000, OUI, &oui_events()), []);
    // A new take, as after a silence the stream was not fed.
    endpointer.reset();
    let finals = run_word(&mut endpointer, 3_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("stop", Lang::En, 1_300))]);
    assert_eq!(endpointer.engine().short_langs(), [Lang::En, Lang::En]);
}

#[test]
fn short_answers_are_not_recovered_unless_asked() {
    let mut endpointer = endpointer(silent_engine(&["oui"]), Lang::Fr);
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    endpointer.reset();
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    endpointer.recover_short_answers(None);
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_short_noise_gives_no_final() {
    // The take is transcribed, but no word comes out, or none that is an
    // answer.
    let mut endpointer = endpointer(silent_engine(&["", "euh"]), Lang::Fr);
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    endpointer.reset();
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    assert_eq!(endpointer.engine().short_takes().len(), 2);
}

#[test]
fn speech_with_text_is_never_transcribed_again() {
    let stt =
        engine(vec![utterance("oui", Some(Lang::Fr), 1_000)], 300, 10_000).hearing_short(&["non"]);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    let finals = run_word(&mut endpointer, 5_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("oui", Lang::Fr, 1_300))]);
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_short_answer_that_goes_on_after_a_pause_is_one_request() {
    // « Non… » from 1 s to 1.3 s, then 600 ms later « mets plutôt un
    // minuteur », whose words the stream gives from 2.1 s.
    let stt = engine(
        vec![utterance(
            "non mets plutôt un minuteur",
            Some(Lang::Fr),
            2_100,
        )],
        300,
        10_000,
    )
    .hearing_short(&["non"]);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    let events = [start(OUI.0), end(OUI.1 + 500), start(1_900), end(3_800)];
    let finals = run_word(&mut endpointer, 6_000, (OUI.0, 3_300), &events);
    assert_eq!(
        finals,
        [(4_350, fin("non mets plutôt un minuteur", Lang::Fr, 3_300))]
    );
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_failed_short_transcription_drops_the_utterance_and_the_stream() {
    let stt = silent_engine(&[]).failing_short();
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_answers(Some(JarvisVoice::Finished));
    let results = feed(&mut endpointer, 0, 5_000, OUI, &oui_events());
    let errors = results.iter().filter(|(_, result)| result.is_err()).count();
    assert!(
        results
            .iter()
            .all(|(_, result)| matches!(result, Ok(None) | Err(_)))
    );
    // One error, when the utterance would end; the stream was reset and the
    // utterance dropped, so it is not tried again.
    assert_eq!(errors, 1);
    assert_eq!(endpointer.engine().resets(), 1);
    assert_eq!(endpointer.engine().short_takes().len(), 1);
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
    assert!(finals.is_empty());
    assert_eq!(endpointer.heard(), "attends une");
    // The text last changed on the block that gave the second word.
    assert_eq!(endpointer.heard_at(), Some(800 * MS));
    endpointer.reset();
    assert_eq!(
        (endpointer.heard_at(), endpointer.heard()),
        (None, String::new())
    );
}

#[test]
fn a_released_key_closes_the_utterance_where_the_audio_stopped() {
    let stt = engine(
        vec![utterance("allume la lampe", Some(Lang::Fr), 500)],
        300,
        10_000,
    );
    let mut endpointer = endpointer(stt, Lang::En);
    // The key is released at 1.2 s, long before the recognizer's own end.
    assert!(run(&mut endpointer, 0, 1_200, &[start(400)]).is_empty());
    let closed = endpointer.finish(1_200 * MS, T0 + 1_200).unwrap();
    assert_eq!(closed, Some(fin("allume la lampe", Lang::Fr, 1_200)));
    // Nothing is left for the next utterance.
    assert_eq!(endpointer.heard(), "");
}

#[test]
fn a_released_key_with_no_speech_gives_nothing() {
    let stt = engine(vec![utterance("rien", None, 500)], 300, 10_000);
    let mut endpointer = endpointer(stt, Lang::Fr);
    assert_eq!(endpointer.finish(0, T0).unwrap(), None);
    // Audio without speech: no start from the detector.
    assert!(run(&mut endpointer, 0, 300, &[]).is_empty());
    assert_eq!(endpointer.finish(300 * MS, T0 + 300).unwrap(), None);
}

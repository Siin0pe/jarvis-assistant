//! The speech engine with Kyutai's Pocket TTS voices (JAR-128, ADR-0042):
//! French with estelle and English with azelma, as `models.lock` installs
//! them, speech that comes in parts, and a stop that ends the computation.
//!
//! Ignored by default, and left out of CI's model tests: the two models
//! weigh 450 MB, and CI's cache is nearly full (`ci.yml`). On the bench
//! machine, with the folders `jarvis-models fetch` installs:
//!
//! ```text
//! JARVIS_TEST_POCKET_FR=<models>/pocket-tts-fr-estelle \
//! JARVIS_TEST_POCKET_EN=<models>/pocket-tts-en-azelma \
//! cargo nextest run -p jarvis-voice --run-ignored only -E 'binary(pocket_model)'
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use jarvis_models::VoiceEngine;
use jarvis_protocol::Lang;
use jarvis_voice::{
    CatalogVoice, SherpaSettings, Speech, StartedVoices, TtsEngine, TtsError, VoiceCatalog, Voices,
};
use tokio_util::sync::CancellationToken;

fn folder(variable: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| panic!("set {variable}"), PathBuf::from)
}

fn pocket(id: &str, lang: Lang, variable: &str) -> CatalogVoice {
    CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Pocket,
        speaker: 0,
        dir: folder(variable),
    }
}

#[expect(clippy::unwrap_used, reason = "test helper")]
fn start(voices: Vec<CatalogVoice>) -> StartedVoices {
    let started = Voices::start(
        VoiceCatalog::new(voices),
        &SherpaSettings { threads: 2 },
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(started.unavailable.is_empty(), "{:?}", started.unavailable);
    started
}

/// Seconds of speech of `speech`, which must be audible.
fn seconds(speech: &Speech) -> f32 {
    assert_eq!(speech.sample_rate, 24_000);
    assert!(speech.samples.iter().all(|sample| sample.is_finite()));
    assert!(
        speech.samples.iter().any(|sample| sample.abs() > 0.01),
        "silent"
    );
    #[expect(clippy::cast_precision_loss, reason = "a sentence is short")]
    let seconds = speech.samples.len() as f32 / speech.sample_rate as f32;
    seconds
}

#[test]
#[ignore = "needs the voices: JARVIS_TEST_POCKET_FR, JARVIS_TEST_POCKET_EN"]
fn speaks_french_with_estelle_and_english_with_azelma() {
    let mut started = start(vec![
        pocket("pocket-tts-fr-estelle", Lang::Fr, "JARVIS_TEST_POCKET_FR"),
        pocket("pocket-tts-en-azelma", Lang::En, "JARVIS_TEST_POCKET_EN"),
    ]);
    let voices = &mut started.voices;
    let french = seconds(
        &voices
            .synthesize("Il fait beau aujourd'hui à Paris.", Lang::Fr)
            .unwrap(),
    );
    assert!((1.0..6.0).contains(&french), "{french} s");
    let english = seconds(
        &voices
            .synthesize("The weather is fine today.", Lang::En)
            .unwrap(),
    );
    assert!((0.5..6.0).contains(&english), "{english} s");
    // Punctuation alone has nothing to say, and is no error.
    assert_eq!(voices.synthesize("…", Lang::Fr).unwrap().samples.len(), 0);
}

#[test]
#[ignore = "needs the voice: JARVIS_TEST_POCKET_FR"]
fn speech_comes_in_parts_and_a_stop_ends_it() {
    let mut started = start(vec![pocket(
        "pocket-tts-fr-estelle",
        Lang::Fr,
        "JARVIS_TEST_POCKET_FR",
    )]);
    let voices = &mut started.voices;
    let sentence = "Voici une phrase assez longue pour que la voix la dise en plusieurs parties.";

    let mut parts = Vec::new();
    voices
        .synthesize_parts(sentence, Lang::Fr, &CancellationToken::new(), &mut |part| {
            parts.push(part.samples.len());
            true
        })
        .unwrap();
    // Kyutai's Mimi gives 80 ms frames at 24 kHz; its decoder takes every
    // frame generated since its last pass, so a part is one frame or more.
    assert!(parts.len() > 1, "{} parts", parts.len());
    assert!(parts.iter().all(|len| len % 1_920 == 0), "{parts:?}");

    // Stopped at its second part: the computation ends once the decoding
    // pass under way (4 frames at most) and the generation step under way
    // end. The sound itself is cut by the output within 10 ms (§6.1); this
    // bound is when the voice is free for the next sentence: up to 550 ms on
    // the reference machine at a load average of 26.
    let stop = CancellationToken::new();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    let mut stopped_at = None;
    voices
        .synthesize_parts(sentence, Lang::Fr, &stop, &mut |_part| {
            if seen.fetch_add(1, Ordering::SeqCst) == 1 {
                stop.cancel();
                stopped_at = Some(Instant::now());
            }
            true
        })
        .unwrap();
    let after = stopped_at.unwrap().elapsed();
    assert!(count.load(Ordering::SeqCst) <= 2, "parts after the stop");
    assert!(
        after.as_millis() < 1_500,
        "{after:?} to end after the stop; parts unstopped: {parts:?}"
    );
}

#[test]
#[ignore = "needs the voice: JARVIS_TEST_POCKET_FR"]
fn a_language_without_a_voice_is_not_spoken() {
    let mut started = start(vec![pocket(
        "pocket-tts-fr-estelle",
        Lang::Fr,
        "JARVIS_TEST_POCKET_FR",
    )]);
    assert_eq!(
        started.voices.synthesize("Hello.", Lang::En),
        Err(TtsError::NoVoice { lang: Lang::En })
    );
}

/// First sound and real-time factor through this engine, for the ticket's
/// estimates on the reference machine (JAR-128): printed, never judged.
#[test]
#[ignore = "needs the voices: JARVIS_TEST_POCKET_FR, JARVIS_TEST_POCKET_EN"]
fn measures_first_sound_and_real_time_factor() {
    let mut started = start(vec![
        pocket("pocket-tts-fr-estelle", Lang::Fr, "JARVIS_TEST_POCKET_FR"),
        pocket("pocket-tts-en-azelma", Lang::En, "JARVIS_TEST_POCKET_EN"),
    ]);
    let sentences = [
        (Lang::Fr, "Bonjour, je suis Jarvis."),
        (
            Lang::Fr,
            "Il fera beau demain à Paris, avec quinze degrés l'après-midi.",
        ),
        (Lang::En, "Good evening, how can I help?"),
        (
            Lang::En,
            "Tomorrow will be sunny in Paris, fifteen degrees in the afternoon.",
        ),
    ];
    for (lang, text) in sentences {
        let begin = Instant::now();
        let mut first = None;
        let mut samples = 0;
        started
            .voices
            .synthesize_parts(text, lang, &CancellationToken::new(), &mut |part| {
                first.get_or_insert_with(|| begin.elapsed());
                samples += part.samples.len();
                true
            })
            .unwrap();
        let total = begin.elapsed();
        #[expect(clippy::cast_precision_loss, reason = "a sentence is short")]
        let audio = samples as f64 / 24_000.0;
        println!(
            "MEASURE {lang:?} first_sound_ms={} total_ms={} audio_s={audio:.2} rtf={:.2} text={text:?}",
            first.unwrap().as_millis(),
            total.as_millis(),
            total.as_secs_f64() / audio,
        );
    }
}

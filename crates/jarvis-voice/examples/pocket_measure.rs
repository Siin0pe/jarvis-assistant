//! Pocket TTS's first sound and real-time factor, for the ticket's
//! estimates on the reference machine (JAR-128, ADR-0042). Printed, never
//! judged: the reference machine is the i5-3470, where a latency of the
//! spec is reported as an estimate (ENF-01, AGENTS.md).
//!
//! On the bench machine, with the folders `jarvis-models fetch` installs:
//!
//! ```text
//! JARVIS_TEST_POCKET_FR=<models>/pocket-tts-fr-estelle \
//! JARVIS_TEST_POCKET_EN=<models>/pocket-tts-en-azelma \
//!     cargo run -p jarvis-voice --example pocket_measure
//! ```

// A bench run by hand on the bench machine: it panics on a missing model
// rather than handling it, and prints its measures.
#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    reason = "a bench that prints its measures"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use jarvis_models::VoiceEngine;
use jarvis_protocol::Lang;
use jarvis_voice::{CatalogVoice, SherpaSettings, StartedVoices, TtsEngine, VoiceCatalog, Voices};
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

fn main() {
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
        let audio = samples as f64 / 24_000.0;
        println!(
            "MEASURE {lang:?} first_sound_ms={} total_ms={} audio_s={audio:.2} rtf={:.2} text={text:?}",
            first.unwrap().as_millis(),
            total.as_millis(),
            total.as_secs_f64() / audio,
        );
    }
}

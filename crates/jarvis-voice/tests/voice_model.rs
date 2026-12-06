//! The speech engine with Coqui's VITS CSS10 French voice through the
//! linked sherpa-onnx (JAR-99): speech per language, a voice change, and a
//! refused voice.
//!
//! Ignored by default: they need the voice, which CI downloads and checks
//! by SHA-256 (`.github/scripts/sherpa-onnx.mjs`). Locally:
//!
//! ```text
//! node .github/scripts/sherpa-onnx.mjs <folder>   # prints the variables to set
//! cargo nextest run -p jarvis-voice --run-ignored only
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use jarvis_models::VoiceEngine;
use jarvis_protocol::Lang;
use jarvis_voice::{
    CatalogVoice, SherpaSettings, TtsEngine, TtsError, VoiceCatalog, VoiceSetupError, Voices,
};

/// The French voice's folder.
fn french_voice() -> PathBuf {
    std::env::var_os("JARVIS_TEST_VOICE_FR")
        .map_or_else(|| panic!("set JARVIS_TEST_VOICE_FR"), PathBuf::from)
}

fn voice(id: &str, lang: Lang) -> CatalogVoice {
    CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Vits,
        speaker: 0,
        dir: french_voice(),
    }
}

/// ADR-0032: 2 threads.
fn settings() -> SherpaSettings {
    SherpaSettings { threads: 2 }
}

/// Seconds of speech of `text`, which must be audible.
#[expect(clippy::unwrap_used, reason = "test helper")]
fn seconds(voices: &mut Voices, text: &str, lang: Lang) -> f32 {
    let speech = voices.synthesize(text, lang).unwrap();
    assert!(speech.samples.iter().all(|sample| sample.is_finite()));
    assert!(
        speech.samples.iter().any(|sample| sample.abs() > 0.01),
        "silent"
    );
    #[expect(clippy::cast_precision_loss, reason = "a sentence is short")]
    let seconds = speech.samples.len() as f32 / speech.sample_rate as f32;
    seconds
}

// Each test loads two voices at most: a load and its warm-up take seconds,
// and nextest kills a test after 30 s.
#[test]
#[ignore = "needs the voice: JARVIS_TEST_VOICE_FR"]
fn speaks_each_language_with_its_voice() {
    // The French model stands for an English voice too: the engine picks a
    // model per language, whichever it is.
    let catalog = VoiceCatalog::new(vec![voice("fr-one", Lang::Fr), voice("en-one", Lang::En)]);
    let mut started = Voices::start(catalog, &settings(), &BTreeMap::new()).unwrap();
    assert!(started.unavailable.is_empty(), "{:?}", started.unavailable);
    let voices = &mut started.voices;
    let french = seconds(voices, "Il fait beau aujourd'hui à Paris.", Lang::Fr);
    assert!((1.0..6.0).contains(&french), "{french} s");
    let english = seconds(voices, "The weather is fine today.", Lang::En);
    assert!((0.5..6.0).contains(&english), "{english} s");
}

#[test]
#[ignore = "needs the voice: JARVIS_TEST_VOICE_FR"]
fn changes_voice_without_a_restart() {
    let catalog = VoiceCatalog::new(vec![voice("fr-one", Lang::Fr), voice("fr-two", Lang::Fr)]);
    let started = Voices::start(catalog, &settings(), &BTreeMap::new()).unwrap();
    let (mut voices, switch) = (started.voices, started.switch);
    assert_eq!(switch.selected()[&Lang::Fr], "fr-one");
    switch
        .select(&BTreeMap::from([(Lang::Fr, "fr-two".to_owned())]))
        .unwrap();
    assert_eq!(switch.selected()[&Lang::Fr], "fr-two");
    assert!(seconds(&mut voices, "Bonsoir.", Lang::Fr) > 0.2);
}

#[test]
#[ignore = "needs the voice: JARVIS_TEST_VOICE_FR"]
fn an_unknown_voice_is_refused_and_a_language_without_one_is_not_spoken() {
    let catalog = VoiceCatalog::new(vec![voice("fr-one", Lang::Fr)]);
    let unknown = BTreeMap::from([(Lang::Fr, "piper-fr-siwis-medium".to_owned())]);
    let error = Voices::start(catalog.clone(), &settings(), &unknown).unwrap_err();
    assert!(matches!(error, VoiceSetupError::UnknownVoice { .. }));
    assert_eq!(error.to_string(), "unknown voice \"piper-fr-siwis-medium\"");

    let started = Voices::start(catalog, &settings(), &BTreeMap::new()).unwrap();
    let (mut voices, switch) = (started.voices, started.switch);
    assert_eq!(
        voices.synthesize("Hello.", Lang::En),
        Err(TtsError::NoVoice { lang: Lang::En })
    );
    let english = BTreeMap::from([(Lang::En, "fr-one".to_owned())]);
    assert!(matches!(
        switch.select(&english),
        Err(VoiceSetupError::WrongLanguage { .. })
    ));
    assert!(seconds(&mut voices, "Toujours là.", Lang::Fr) > 0.2);
}

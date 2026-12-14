//! Tests of the voice samples: one WAV per voice of the manifest, named
//! after its id and at the voice's rate, and a voice that fails fails the
//! run.

use std::path::Path;
use std::time::Duration;

use jarvis_models::{Manifest, VoiceEngine};
use jarvis_protocol::{Lang, voice_sample};
use jarvis_voice::{CatalogVoice, TtsEngine};

use super::{catalog_voices, notice, speak_each};
use crate::tts::fake::{FAKE_SAMPLE_RATE, FakeVoice};

fn voice(id: &str, lang: Lang) -> CatalogVoice {
    CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Pocket,
        speaker: 0,
        dir: Path::new("models").join(id),
    }
}

fn fake() -> Box<dyn TtsEngine> {
    Box::new(
        FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::from_millis(10)).with_level(0.25),
    )
}

#[test]
fn every_voice_of_models_lock_is_sampled_from_its_own_folder() {
    let manifest = Manifest::bundled().unwrap();
    let voices = catalog_voices(&manifest, Path::new("models"));
    let listed: Vec<_> = manifest
        .voices()
        .map(|(model, _)| model.id.clone())
        .collect();
    assert_eq!(
        voices.iter().map(|v| v.id.clone()).collect::<Vec<_>>(),
        listed
    );
    for lang in [Lang::Fr, Lang::En] {
        assert!(
            voices.iter().any(|v| v.lang == lang),
            "no voice for {lang:?}"
        );
    }
    for voice in &voices {
        assert_eq!(voice.dir, Path::new("models").join(&voice.id));
    }
}

#[test]
fn each_voice_says_the_test_sentence_into_a_wav_named_after_it() {
    let out = tempfile::tempdir().unwrap();
    let voices = [voice("estelle", Lang::Fr), voice("azelma", Lang::En)];
    let mut asked = Vec::new();
    let written = speak_each(&voices, out.path(), |voice| {
        asked.push(voice.id.clone());
        Ok(fake())
    })
    .unwrap();
    assert_eq!(asked, ["estelle", "azelma"]);
    assert_eq!(
        written,
        [
            out.path().join("estelle.wav"),
            out.path().join("azelma.wav")
        ]
    );
    for (path, lang) in written.iter().zip([Lang::Fr, Lang::En]) {
        let reader = hound::WavReader::open(path).unwrap();
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, FAKE_SAMPLE_RATE);
        // 10 ms of speech per character of the language's sentence.
        let chars = u32::try_from(voice_sample(lang).chars().count()).unwrap();
        assert_eq!(reader.duration(), FAKE_SAMPLE_RATE / 100 * chars);
    }
}

#[test]
fn a_voice_that_cannot_load_fails_the_run_and_is_named() {
    let out = tempfile::tempdir().unwrap();
    let voices = [voice("estelle", Lang::Fr), voice("broken", Lang::Fr)];
    let error = speak_each(&voices, out.path(), |voice| {
        if voice.id == "broken" {
            anyhow::bail!("missing model file");
        }
        Ok(fake())
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("broken"), "{error:#}");
}

#[test]
fn a_voice_that_cannot_speak_its_sample_fails_the_run() {
    let out = tempfile::tempdir().unwrap();
    let voices = [voice("azelma", Lang::En)];
    let error = speak_each(&voices, out.path(), |_| {
        Ok(Box::new(
            FakeVoice::new(Duration::ZERO, Duration::ZERO, Duration::from_millis(10))
                .failing_on(voice_sample(Lang::En)),
        ))
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("azelma"), "{error:#}");
    assert!(!out.path().join("azelma.wav").exists());
}

#[test]
fn a_voice_that_gives_no_sound_fails_the_run() {
    let out = tempfile::tempdir().unwrap();
    let voices = [voice("mute", Lang::Fr)];
    let error = speak_each(&voices, out.path(), |_| {
        Ok(Box::new(FakeVoice::new(
            Duration::ZERO,
            Duration::ZERO,
            Duration::ZERO,
        )))
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("mute"), "{error:#}");
}

#[derive(Debug, clap::Parser)]
struct Samples {
    #[command(flatten)]
    args: super::SamplesArgs,
}

#[test]
fn listing_needs_no_folder_and_speaking_needs_both() {
    use clap::Parser as _;
    let listed = Samples::try_parse_from(["samples", "--list"]).unwrap();
    assert!(listed.args.list);
    let spoken =
        Samples::try_parse_from(["samples", "--models", "models", "--out", "samples"]).unwrap();
    assert!(!spoken.args.list);
    assert!(Samples::try_parse_from(["samples"]).is_err());
    assert!(Samples::try_parse_from(["samples", "--models", "models"]).is_err());
    assert!(Samples::try_parse_from(["samples", "--list", "--out", "samples"]).is_err());
}

#[test]
fn the_notice_names_each_voice_and_its_license() {
    let manifest = Manifest::bundled().unwrap();
    let text = notice(&manifest);
    for (model, voice) in manifest.voices() {
        assert!(
            text.contains(&format!("{}.ogg: {}", model.id, voice.name)),
            "{text}"
        );
        assert!(text.contains(&model.license), "{text}");
    }
}

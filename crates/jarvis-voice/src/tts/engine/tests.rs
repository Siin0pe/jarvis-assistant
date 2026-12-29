use std::path::PathBuf;

use jarvis_protocol::VoiceEngine;

use super::fake::{FakeLoader, FakePriority, Shared};
use super::{
    Arc, BTreeMap, CatalogVoice, Lang, StartedVoices, TtsEngine, TtsError, VoiceCatalog,
    VoiceModel, VoiceSetupError, Voices,
};

fn voice(id: &str, lang: Lang, speaker: u32) -> CatalogVoice {
    CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Pocket,
        speaker,
        dir: PathBuf::from(id),
    }
}

/// Two French voices and one English, each speaking its speaker id.
fn catalog() -> VoiceCatalog {
    VoiceCatalog::new(vec![
        voice("fr-a", Lang::Fr, 1),
        voice("fr-b", Lang::Fr, 2),
        voice("en-a", Lang::En, 3),
    ])
}

fn start(catalog: VoiceCatalog, loader: FakeLoader) -> (StartedVoices, Shared) {
    let seen = Arc::clone(&loader.seen);
    let started = Voices::with_loader(
        catalog,
        Arc::new(loader),
        Arc::new(FakePriority(Arc::clone(&seen))),
        &BTreeMap::new(),
    )
    .unwrap();
    (started, seen)
}

/// The voices loaded, sorted: voices load at once, in no set order.
fn loaded(seen: &Shared) -> Vec<String> {
    let mut ids: Vec<_> = seen.lock().loads.iter().map(|(id, _)| id.clone()).collect();
    ids.sort();
    ids
}

fn spoken_by(voices: &mut Voices, lang: Lang) -> Result<f32, TtsError> {
    voices
        .synthesize("Une phrase.", lang)
        .map(|speech| speech.samples[0])
}

fn choose(lang: Lang, id: &str) -> BTreeMap<Lang, String> {
    BTreeMap::from([(lang, id.to_owned())])
}

#[test]
fn speaks_each_language_with_its_voice_warmed_up_on_a_raised_thread() {
    let (mut started, seen) = start(catalog(), FakeLoader::default());
    assert!(started.unavailable.is_empty());
    // One warm-up sentence per voice, in its language, before any answer.
    let mut warm_ups = seen.lock().spoken.clone();
    warm_ups.sort();
    assert_eq!(warm_ups, ["Bonjour, je suis prêt.", "Hello, I am ready."]);
    let loading = Some("jarvis-tts-load".to_owned());
    assert!(seen.lock().loads.iter().all(|(_, on)| *on == loading));
    assert_eq!(seen.lock().raised_on, [loading.clone(), loading]);
    assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 1.0);
    assert_eq!(spoken_by(&mut started.voices, Lang::En).unwrap(), 3.0);
}

#[test]
fn a_language_without_a_voice_is_refused_not_spoken_by_another() {
    let catalog = VoiceCatalog::new(vec![voice("fr-a", Lang::Fr, 0)]);
    let (mut started, _) = start(catalog, FakeLoader::default());
    assert_eq!(
        started.voices.synthesize("Hello.", Lang::En),
        Err(TtsError::NoVoice { lang: Lang::En })
    );
}

#[test]
fn a_voice_that_fails_at_start_silences_its_language_only() {
    let loader = FakeLoader {
        broken: Some("en-a"),
        ..FakeLoader::default()
    };
    let (mut started, _) = start(catalog(), loader);
    assert!(matches!(
        &started.unavailable[&Lang::En],
        VoiceSetupError::WarmUp { id, .. } if id == "en-a"
    ));
    assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 1.0);
    assert_eq!(
        spoken_by(&mut started.voices, Lang::En),
        Err(TtsError::NoVoice { lang: Lang::En })
    );
}

#[test]
fn a_switch_loads_only_the_new_voice_and_frees_the_old_one_later() {
    let (mut started, seen) = start(catalog(), FakeLoader::default());
    started.switch.select(&choose(Lang::Fr, "fr-b")).unwrap();
    assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 2.0);
    assert_eq!(spoken_by(&mut started.voices, Lang::En).unwrap(), 3.0);
    // The English voice in use was kept, not loaded again; the French
    // one it replaced lives until the next switch, so the synthesis
    // thread never frees it.
    assert_eq!(loaded(&seen), ["en-a", "fr-a", "fr-b"]);
    assert_eq!(seen.lock().drops, [] as [String; 0]);
    started.switch.select(&BTreeMap::new()).unwrap();
    assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 1.0);
    assert_eq!(seen.lock().drops, ["fr-a"], "the first fr-a, replaced");
}

#[test]
fn a_refused_or_failed_switch_changes_nothing() {
    let loader = FakeLoader {
        missing: Some("fr-b"),
        ..FakeLoader::default()
    };
    let (mut started, seen) = start(catalog(), loader);
    let mut choices = choose(Lang::Fr, "fr-b");
    choices.insert(Lang::En, "fr-a".to_owned());
    assert!(matches!(
        started.switch.select(&choices),
        Err(VoiceSetupError::WrongLanguage { .. })
    ));
    assert_eq!(loaded(&seen), ["en-a", "fr-a"], "checked before loading");
    assert!(matches!(
        started.switch.select(&choose(Lang::Fr, "fr-b")),
        Err(VoiceSetupError::MissingFile(_))
    ));
    assert_eq!(started.switch.selected()[&Lang::Fr], "fr-a");
    assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 1.0);
}

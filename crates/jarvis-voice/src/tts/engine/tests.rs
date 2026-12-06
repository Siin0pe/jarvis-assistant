use std::path::PathBuf;

use jarvis_models::VoiceEngine;

use super::*;
use crate::priority::{Priority, PriorityError, Raised};

/// A model that answers with one sample: the index of its voice in the
/// catalog, so a test knows which voice spoke.
struct FakeModel {
    sample: f32,
    log: Arc<Mutex<Vec<String>>>,
    fail: bool,
}

impl VoiceModel for FakeModel {
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError> {
        self.log.lock().push(text.to_owned());
        if self.fail {
            return Err(TtsError::Synthesis("broken".to_owned()));
        }
        Ok(Speech {
            samples: vec![self.sample],
            sample_rate: 16_000,
        })
    }
}

#[derive(Default)]
struct FakeLoader {
    /// Voices loaded, in order, with the name of the loading thread.
    loads: Mutex<Vec<(String, Option<String>)>>,
    /// Sentences synthesized, warm-ups included.
    spoken: Arc<Mutex<Vec<String>>>,
    /// A voice that fails to load.
    missing: Option<String>,
    /// A voice that fails to synthesize.
    broken: Option<String>,
}

impl VoiceLoader for FakeLoader {
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        let thread = std::thread::current().name().map(str::to_owned);
        self.loads.lock().push((voice.id.clone(), thread));
        if self.missing.as_deref() == Some(voice.id.as_str()) {
            return Err(VoiceSetupError::MissingFile(voice.dir.clone()));
        }
        Ok(Box::new(FakeModel {
            sample: f32::from(u8::try_from(voice.speaker).unwrap()),
            log: Arc::clone(&self.spoken),
            fail: self.broken.as_deref() == Some(voice.id.as_str()),
        }))
    }
}

#[derive(Debug, Default)]
struct FakePriority {
    raised_on: Mutex<Vec<Option<String>>>,
}

impl ThreadPriority for FakePriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        let thread = std::thread::current().name().map(str::to_owned);
        self.raised_on.lock().push(thread);
        Ok(Raised {
            before: Priority::Nice(0),
            after: Priority::Nice(-10),
        })
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        Ok(Priority::Nice(0))
    }
}

/// Two French voices and one English, each speaking its speaker id.
fn catalog() -> VoiceCatalog {
    let voice = |id: &str, lang, speaker| CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Vits,
        speaker,
        dir: PathBuf::from(id),
    };
    VoiceCatalog::new(vec![
        voice("fr-a", Lang::Fr, 1),
        voice("fr-b", Lang::Fr, 2),
        voice("en-a", Lang::En, 3),
    ])
}

fn start(
    loader: &Arc<FakeLoader>,
    choices: &BTreeMap<Lang, String>,
) -> Result<(Voices, VoiceSwitch), VoiceSetupError> {
    Voices::with_loader(
        catalog(),
        Arc::clone(loader) as Arc<dyn VoiceLoader>,
        Arc::new(FakePriority::default()),
        choices,
    )
}

fn loaded(loader: &FakeLoader) -> Vec<String> {
    loader
        .loads
        .lock()
        .iter()
        .map(|(id, _)| id.clone())
        .collect()
}

fn spoken_by(voices: &mut Voices, lang: Lang) -> Result<f32, TtsError> {
    voices
        .synthesize("Une phrase.", lang)
        .map(|speech| speech.samples[0])
}

#[test]
fn speaks_each_language_with_its_voice() {
    let loader = Arc::new(FakeLoader::default());
    let (mut voices, switch) = start(&loader, &BTreeMap::new()).unwrap();
    assert_eq!(spoken_by(&mut voices, Lang::Fr).unwrap(), 1.0);
    assert_eq!(spoken_by(&mut voices, Lang::En).unwrap(), 3.0);
    assert_eq!(
        switch.selected(),
        BTreeMap::from([(Lang::Fr, "fr-a".to_owned()), (Lang::En, "en-a".to_owned())])
    );
}

#[test]
fn each_voice_is_warmed_up_as_it_loads_on_a_raised_thread() {
    let loader = Arc::new(FakeLoader::default());
    let priority = Arc::new(FakePriority::default());
    Voices::with_loader(
        catalog(),
        Arc::clone(&loader) as Arc<dyn VoiceLoader>,
        Arc::clone(&priority) as Arc<dyn ThreadPriority>,
        &BTreeMap::new(),
    )
    .unwrap();
    // One warm-up sentence per voice, in its language, before any answer.
    let mut spoken = loader.spoken.lock().clone();
    spoken.sort();
    assert_eq!(spoken, ["Bonjour, je suis prêt.", "Hello, I am ready."]);
    let thread = Some("jarvis-tts-load".to_owned());
    assert!(loader.loads.lock().iter().all(|(_, on)| *on == thread));
    assert_eq!(*priority.raised_on.lock(), [thread]);
}

#[test]
fn a_language_without_a_voice_is_refused_not_spoken_by_another() {
    let loader = Arc::new(FakeLoader::default());
    let catalog = VoiceCatalog::new(vec![catalog_voice("fr-a", Lang::Fr)]);
    let (mut voices, _switch) = Voices::with_loader(
        catalog,
        Arc::clone(&loader) as Arc<dyn VoiceLoader>,
        Arc::new(FakePriority::default()),
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        voices.synthesize("Hello.", Lang::En),
        Err(TtsError::NoVoice { lang: Lang::En })
    );
}

fn catalog_voice(id: &str, lang: Lang) -> CatalogVoice {
    CatalogVoice {
        id: id.to_owned(),
        lang,
        engine: VoiceEngine::Vits,
        speaker: 0,
        dir: PathBuf::from(id),
    }
}

#[test]
fn a_switch_changes_the_voice_without_reloading_the_others() {
    let loader = Arc::new(FakeLoader::default());
    let (mut voices, switch) = start(&loader, &BTreeMap::new()).unwrap();
    switch
        .select(&BTreeMap::from([(Lang::Fr, "fr-b".to_owned())]))
        .unwrap();
    assert_eq!(spoken_by(&mut voices, Lang::Fr).unwrap(), 2.0);
    assert_eq!(spoken_by(&mut voices, Lang::En).unwrap(), 3.0);
    // The English voice in use was kept, not loaded again.
    assert_eq!(loaded(&loader), ["fr-a", "en-a", "fr-b"]);
    switch.select(&BTreeMap::new()).unwrap();
    assert_eq!(spoken_by(&mut voices, Lang::Fr).unwrap(), 1.0);
    assert_eq!(
        loaded(&loader).len(),
        4,
        "fr-a was dropped, so it loads again"
    );
}

#[test]
fn a_refused_switch_changes_nothing_and_loads_nothing() {
    let loader = Arc::new(FakeLoader::default());
    let (mut voices, switch) = start(&loader, &BTreeMap::new()).unwrap();
    let error = switch
        .select(&BTreeMap::from([
            (Lang::Fr, "fr-b".to_owned()),
            (Lang::En, "nope".to_owned()),
        ]))
        .unwrap_err();
    assert!(matches!(error, VoiceSetupError::UnknownVoice { id } if id == "nope"));
    assert_eq!(loaded(&loader), ["fr-a", "en-a"]);
    assert_eq!(spoken_by(&mut voices, Lang::Fr).unwrap(), 1.0);
}

#[test]
fn a_voice_that_fails_to_load_or_warm_up_keeps_the_voices_in_use() {
    let loader = Arc::new(FakeLoader {
        missing: Some("fr-b".to_owned()),
        broken: Some("en-a".to_owned()),
        ..FakeLoader::default()
    });
    let fr_only = BTreeMap::from([(Lang::Fr, "fr-a".to_owned())]);
    // The broken English voice fails its warm-up at start.
    assert!(matches!(
        start(&loader, &fr_only),
        Err(VoiceSetupError::WarmUp { id, .. }) if id == "en-a"
    ));

    let catalog = VoiceCatalog::new(vec![
        catalog_voice("fr-a", Lang::Fr),
        catalog_voice("fr-b", Lang::Fr),
    ]);
    let (_voices, switch) = Voices::with_loader(
        catalog,
        Arc::clone(&loader) as Arc<dyn VoiceLoader>,
        Arc::new(FakePriority::default()),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(matches!(
        switch.select(&BTreeMap::from([(Lang::Fr, "fr-b".to_owned())])),
        Err(VoiceSetupError::MissingFile(_))
    ));
    assert_eq!(switch.selected()[&Lang::Fr], "fr-a");
}

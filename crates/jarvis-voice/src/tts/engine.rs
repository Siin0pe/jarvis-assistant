//! The voice engine behind [`TtsEngine`] (JAR-99): one loaded voice per
//! language, chosen from the [`VoiceCatalog`], warmed up as it loads, and
//! changed without a restart through its [`VoiceSwitch`].
//!
//! ```text
//! VoiceSwitch::select ──► load + warm up (raised thread) ──► ArcSwap ◄── Voices::synthesize
//! ```
//!
//! The synthesis thread reads the voices as a snapshot, without a lock: a
//! switch loads the new voices beside the ones in use, then swaps them, so
//! a sentence under way ends with the voice it started with. The switch
//! keeps the voices it replaced until the next one: a model is freed on a
//! switch's thread, never on the synthesis thread between two sentences.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwap;
use jarvis_protocol::Lang;
use parking_lot::Mutex;

use super::ports::{Speech, TtsEngine, TtsError};
use super::voices::{CatalogVoice, VoiceCatalog, VoiceSetupError};
use crate::priority::{SystemPriority, ThreadPriority, raise_voice_thread};

mod ports;
mod sherpa;

use ports::{VoiceLoader, VoiceModel};
pub use sherpa::SherpaSettings;

/// A voice in use.
struct LoadedVoice {
    id: String,
    model: Box<dyn VoiceModel>,
}

/// The voice of each language.
type InUse = HashMap<Lang, Arc<LoadedVoice>>;

/// The sentence each voice speaks into memory as it loads, so that the
/// first answer does not pay for the model's first run.
fn warm_up_sentence(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Bonjour, je suis prêt.",
        Lang::En => "Hello, I am ready.",
    }
}

/// The voice engine: give it to the [`Speaker`](crate::Speaker). It speaks
/// each language with the voice its [`VoiceSwitch`] selected, and refuses
/// a language without one with [`TtsError::NoVoice`].
pub struct Voices {
    in_use: Arc<ArcSwap<InUse>>,
}

impl std::fmt::Debug for Voices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Voices")
            .field("in_use", &ids(&self.in_use.load()))
            .finish()
    }
}

/// Changes the voices of a running [`Voices`] (`configure`, on
/// `settings.changed`).
pub struct VoiceSwitch {
    catalog: VoiceCatalog,
    loader: Arc<dyn VoiceLoader>,
    priority: Arc<dyn ThreadPriority>,
    in_use: Arc<ArcSwap<InUse>>,
    /// The voices the last switch replaced. Held by a switch from its check
    /// to its swap: two switches at once apply in the order they took it,
    /// the last one wins.
    switching: Mutex<Option<Arc<InUse>>>,
}

/// What [`Voices::start`] gives.
#[derive(Debug)]
pub struct StartedVoices {
    /// The engine, for the [`Speaker`](crate::Speaker).
    pub voices: Voices,
    /// Changes its voices.
    pub switch: VoiceSwitch,
    /// The languages whose voice could not be loaded or warmed up: they
    /// get [`TtsError::NoVoice`], the others speak.
    pub unavailable: BTreeMap<Lang, VoiceSetupError>,
}

impl std::fmt::Debug for VoiceSwitch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceSwitch")
            .field("catalog", &self.catalog)
            .field("in_use", &ids(&self.in_use.load()))
            .finish_non_exhaustive()
    }
}

fn ids(in_use: &InUse) -> BTreeMap<Lang, String> {
    in_use
        .iter()
        .map(|(lang, voice)| (*lang, voice.id.clone()))
        .collect()
}

impl Voices {
    /// Loads and warms up the voice of each language, sherpa-onnx's
    /// models, from `choices` (`CoreSettings.voices`); a language without a
    /// choice gets its first voice in the catalog. Each language loads on
    /// its own: a voice that fails (a model not downloaded yet) leaves its
    /// language without a voice, listed in
    /// [`unavailable`](StartedVoices::unavailable), and the others speak.
    /// Blocking: call it off the async threads.
    ///
    /// # Errors
    ///
    /// A [`VoiceSetupError`] when a choice is unknown or of another
    /// language, or a setting is out of range.
    pub fn start(
        catalog: VoiceCatalog,
        settings: &SherpaSettings,
        choices: &BTreeMap<Lang, String>,
    ) -> Result<StartedVoices, VoiceSetupError> {
        Self::with_loader(
            catalog,
            Arc::new(sherpa::SherpaLoader::new(settings)?),
            Arc::new(SystemPriority),
            choices,
        )
    }

    pub(crate) fn with_loader(
        catalog: VoiceCatalog,
        loader: Arc<dyn VoiceLoader>,
        priority: Arc<dyn ThreadPriority>,
        choices: &BTreeMap<Lang, String>,
    ) -> Result<StartedVoices, VoiceSetupError> {
        let in_use = Arc::new(ArcSwap::from_pointee(InUse::new()));
        let switch = VoiceSwitch {
            catalog,
            loader,
            priority,
            in_use: Arc::clone(&in_use),
            switching: Mutex::new(None),
        };
        let mut ready = InUse::new();
        let mut unavailable = BTreeMap::new();
        let chosen: Vec<_> = switch.catalog.choose(choices)?.into_iter().collect();
        for ((lang, voice), loaded) in chosen.iter().zip(switch.load_raised(&chosen)) {
            match loaded {
                Ok(model) => {
                    ready.insert(*lang, model);
                }
                Err(error) => {
                    tracing::warn!(?lang, voice = %voice.id, %error, "voice unavailable");
                    unavailable.insert(*lang, error);
                }
            }
        }
        in_use.store(Arc::new(ready));
        Ok(StartedVoices {
            voices: Self { in_use },
            switch,
            unavailable,
        })
    }
}

impl TtsEngine for Voices {
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        let voice = self
            .in_use
            .load()
            .get(&lang)
            .cloned()
            .ok_or(TtsError::NoVoice { lang })?;
        voice.model.synthesize(text)
    }
}

impl VoiceSwitch {
    /// Selects the voice of each language from `choices`, as
    /// [`Voices::start`] does: a voice already in use is kept as is, a new
    /// one is loaded and warmed up before it replaces the old one. Nothing
    /// changes when a choice is refused or a voice fails to load. Blocking.
    ///
    /// # Errors
    ///
    /// As [`Voices::start`].
    pub fn select(&self, choices: &BTreeMap<Lang, String>) -> Result<(), VoiceSetupError> {
        let mut replaced = self.switching.lock();
        let chosen = self.catalog.choose(choices)?;
        let current = self.in_use.load_full();
        let mut next = InUse::new();
        let mut to_load = Vec::new();
        for (lang, voice) in chosen {
            match current.values().find(|loaded| loaded.id == voice.id) {
                Some(loaded) => {
                    next.insert(lang, Arc::clone(loaded));
                }
                None => to_load.push((lang, voice)),
            }
        }
        for ((lang, _), loaded) in to_load.iter().zip(self.load_raised(&to_load)) {
            next.insert(*lang, loaded?);
        }
        self.in_use.store(Arc::new(next));
        // Drops the voices the previous switch replaced, here.
        *replaced = Some(current);
        Ok(())
    }

    /// The voice in use for each language.
    #[must_use]
    pub fn selected(&self) -> BTreeMap<Lang, String> {
        ids(&self.in_use.load())
    }

    /// Loads and warms up `voices` at once, each on its own thread raised
    /// above other programs (on Linux, the threads ONNX Runtime starts for
    /// a model inherit its priority), and gives one result per voice, in
    /// order: the slowest voice sets the wait, and one that fails leaves
    /// the others loaded.
    fn load_raised(
        &self,
        voices: &[(Lang, &CatalogVoice)],
    ) -> Vec<Result<Arc<LoadedVoice>, VoiceSetupError>> {
        std::thread::scope(|scope| {
            let loading: Vec<_> = voices
                .iter()
                .map(|&(lang, voice)| {
                    std::thread::Builder::new()
                        .name("jarvis-tts-load".to_owned())
                        .spawn_scoped(scope, move || {
                            raise_voice_thread(self.priority.as_ref());
                            self.load(lang, voice).map(Arc::new)
                        })
                })
                .collect();
            loading
                .into_iter()
                .map(|thread| {
                    thread
                        .map_err(|_| VoiceSetupError::Thread)?
                        .join()
                        .map_err(|_| VoiceSetupError::Thread)?
                })
                .collect()
        })
    }

    fn load(&self, lang: Lang, voice: &CatalogVoice) -> Result<LoadedVoice, VoiceSetupError> {
        let start = Instant::now();
        let model = self.loader.load(voice)?;
        model
            .synthesize(warm_up_sentence(lang))
            .map_err(|error| VoiceSetupError::WarmUp {
                id: voice.id.clone(),
                reason: error.to_string(),
            })?;
        tracing::info!(
            voice = %voice.id,
            ?lang,
            ms = start.elapsed().as_millis(),
            "voice loaded and warmed up"
        );
        Ok(LoadedVoice {
            id: voice.id.clone(),
            model,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jarvis_models::VoiceEngine;

    use super::*;
    use crate::priority::{Priority, PriorityError, Raised};

    /// What the fakes saw: voices loaded and dropped, sentences spoken
    /// (warm-ups included), and the thread each load ran on.
    #[derive(Debug, Default)]
    struct Seen {
        loads: Vec<(String, Option<String>)>,
        drops: Vec<String>,
        spoken: Vec<String>,
        raised_on: Vec<Option<String>>,
    }

    type Shared = Arc<Mutex<Seen>>;

    fn thread_name() -> Option<String> {
        std::thread::current().name().map(str::to_owned)
    }

    /// Answers with one sample, its voice's speaker id, so a test knows
    /// which voice spoke.
    struct FakeModel {
        id: String,
        sample: f32,
        seen: Shared,
        fail: bool,
    }

    impl VoiceModel for FakeModel {
        fn synthesize(&self, text: &str) -> Result<Speech, TtsError> {
            self.seen.lock().spoken.push(text.to_owned());
            if self.fail {
                return Err(TtsError::Synthesis("broken".to_owned()));
            }
            Ok(Speech {
                samples: vec![self.sample],
                sample_rate: 16_000,
            })
        }
    }

    impl Drop for FakeModel {
        fn drop(&mut self) {
            self.seen.lock().drops.push(self.id.clone());
        }
    }

    /// Loads fake models; `missing` fails to load, `broken` to speak.
    #[derive(Default)]
    struct FakeLoader {
        seen: Shared,
        missing: Option<&'static str>,
        broken: Option<&'static str>,
    }

    impl VoiceLoader for FakeLoader {
        fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
            self.seen
                .lock()
                .loads
                .push((voice.id.clone(), thread_name()));
            if self.missing == Some(voice.id.as_str()) {
                return Err(VoiceSetupError::MissingFile(voice.dir.clone()));
            }
            Ok(Box::new(FakeModel {
                id: voice.id.clone(),
                sample: f32::from(u8::try_from(voice.speaker).unwrap()),
                seen: Arc::clone(&self.seen),
                fail: self.broken == Some(voice.id.as_str()),
            }))
        }
    }

    #[derive(Debug)]
    struct FakePriority(Shared);

    impl ThreadPriority for FakePriority {
        fn raise_current(&self) -> Result<Raised, PriorityError> {
            self.0.lock().raised_on.push(thread_name());
            Ok(Raised {
                before: Priority::Nice(0),
                after: Priority::Nice(-10),
            })
        }

        fn current(&self) -> Result<Priority, PriorityError> {
            Ok(Priority::Nice(0))
        }
    }

    fn voice(id: &str, lang: Lang, speaker: u32) -> CatalogVoice {
        CatalogVoice {
            id: id.to_owned(),
            lang,
            engine: VoiceEngine::Vits,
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
        choices.insert(Lang::En, "nope".to_owned());
        assert_eq!(
            started.switch.select(&choices),
            Err(VoiceSetupError::UnknownVoice {
                id: "nope".to_owned()
            })
        );
        assert_eq!(loaded(&seen), ["en-a", "fr-a"], "checked before loading");
        assert!(matches!(
            started.switch.select(&choose(Lang::Fr, "fr-b")),
            Err(VoiceSetupError::MissingFile(_))
        ));
        assert_eq!(started.switch.selected()[&Lang::Fr], "fr-a");
        assert_eq!(spoken_by(&mut started.voices, Lang::Fr).unwrap(), 1.0);
    }
}

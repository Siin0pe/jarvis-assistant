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
use jarvis_models::VoiceEngine;
use jarvis_protocol::Lang;
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::ports::{Speech, TtsEngine, TtsError};
use super::voices::{CatalogVoice, VoiceCatalog, VoiceSetupError};
use crate::priority::{SystemPriority, ThreadPriority, raise_voice_thread};

#[cfg(test)]
mod fake;
mod files;
mod pocket;
mod ports;
mod sherpa;

use ports::{VoiceLoader, VoiceModel};
pub use sherpa::SherpaSettings;

/// The loader of each engine (ADR-0035, ADR-0042): sherpa-onnx for VITS,
/// Kyutai's model code for Pocket TTS.
struct Engines {
    sherpa: sherpa::SherpaLoader,
    pocket: pocket::PocketLoader,
}

impl VoiceLoader for Engines {
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        match voice.engine {
            VoiceEngine::Pocket => self.pocket.load(voice),
            _ => self.sherpa.load(voice),
        }
    }
}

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
    /// Loads and warms up the voice of each language, Pocket TTS's models
    /// through Kyutai's code and VITS's through sherpa-onnx, from `choices` (`CoreSettings.voices`); a language without a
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
            Arc::new(Engines {
                sherpa: sherpa::SherpaLoader::new(settings)?,
                pocket: pocket::PocketLoader::new(),
            }),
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

    fn synthesize_parts(
        &mut self,
        text: &str,
        lang: Lang,
        stop: &CancellationToken,
        part: &mut (dyn FnMut(Speech) -> bool + Send),
    ) -> Result<(), TtsError> {
        let voice = self
            .in_use
            .load()
            .get(&lang)
            .cloned()
            .ok_or(TtsError::NoVoice { lang })?;
        voice.model.synthesize_parts(text, stop, part)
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

    /// Whether a voice speaks `lang`: without one, a sentence would fail
    /// with [`TtsError::NoVoice`]. Reads the voices in use without a lock or
    /// a copy.
    #[must_use]
    pub fn speaks(&self, lang: Lang) -> bool {
        self.in_use.load().contains_key(&lang)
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
            // Every thread starts before any is joined: the voices load at
            // once, and the slowest sets the wait (JAR-129).
            #[expect(
                clippy::needless_collect,
                reason = "every thread starts before any is joined, so the voices load at once"
            )]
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
                        .map_err(|_refused| VoiceSetupError::Thread)?
                        .join()
                        .map_err(|_panic| VoiceSetupError::Thread)?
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
mod tests;

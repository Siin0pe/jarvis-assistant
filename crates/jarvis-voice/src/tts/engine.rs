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
//! a sentence under way ends with the voice it started with.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Instant;

use arc_swap::ArcSwap;
use jarvis_protocol::Lang;
use parking_lot::Mutex;

use super::ports::{Speech, TtsEngine, TtsError};
use super::voices::{CatalogVoice, VoiceCatalog, VoiceSetupError};
use crate::priority::{SystemPriority, ThreadPriority, raise_voice_thread};

mod sherpa;

pub use sherpa::SherpaSettings;

/// A loaded voice: the model of one [`CatalogVoice`].
pub(crate) trait VoiceModel: Send + Sync {
    /// Synthesizes one sentence. Blocking.
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError>;
}

/// Loads a voice's model. Blocking: a model takes up to seconds.
pub(crate) trait VoiceLoader: Send + Sync {
    /// Loads `voice`.
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError>;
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
    /// Held by a switch from its check to its swap: two switches at once
    /// apply in the order they took it, the last one wins.
    switching: Mutex<()>,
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
    /// choice gets its first voice in the catalog. Blocking: call it off
    /// the async threads.
    ///
    /// # Errors
    ///
    /// A [`VoiceSetupError`] when a choice is unknown or of another
    /// language, or a voice cannot be loaded or warmed up.
    pub fn start(
        catalog: VoiceCatalog,
        settings: &SherpaSettings,
        choices: &BTreeMap<Lang, String>,
    ) -> Result<(Self, VoiceSwitch), VoiceSetupError> {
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
    ) -> Result<(Self, VoiceSwitch), VoiceSetupError> {
        let in_use = Arc::new(ArcSwap::from_pointee(InUse::new()));
        let switch = VoiceSwitch {
            catalog,
            loader,
            priority,
            in_use: Arc::clone(&in_use),
            switching: Mutex::new(()),
        };
        switch.select(choices)?;
        Ok((Self { in_use }, switch))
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
        let _switching = self.switching.lock();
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
        if !to_load.is_empty() {
            next.extend(self.load_raised(&to_load)?);
        }
        self.in_use.store(Arc::new(next));
        Ok(())
    }

    /// The voice in use for each language.
    #[must_use]
    pub fn selected(&self) -> BTreeMap<Lang, String> {
        ids(&self.in_use.load())
    }

    /// The catalog the voices are chosen from.
    #[must_use]
    pub fn catalog(&self) -> &VoiceCatalog {
        &self.catalog
    }

    /// Loads and warms up `voices` on a thread raised above other
    /// programs: on Linux, the threads ONNX Runtime starts for a model
    /// inherit its priority.
    fn load_raised(
        &self,
        voices: &[(Lang, &CatalogVoice)],
    ) -> Result<Vec<(Lang, Arc<LoadedVoice>)>, VoiceSetupError> {
        std::thread::scope(|scope| {
            let loading = std::thread::Builder::new()
                .name("jarvis-tts-load".to_owned())
                .spawn_scoped(scope, || {
                    raise_voice_thread(self.priority.as_ref());
                    voices
                        .iter()
                        .map(|(lang, voice)| Ok((*lang, Arc::new(self.load(*lang, voice)?))))
                        .collect()
                })
                .map_err(|_| VoiceSetupError::Thread)?;
            loading.join().map_err(|_| VoiceSetupError::Thread)?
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

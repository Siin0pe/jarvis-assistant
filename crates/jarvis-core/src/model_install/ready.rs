//! What the installer tells when a language model is ready, and
//! when the listening models are.

use jarvis_protocol::{InstallPhase, ModelInstall, ModelItemStatus, ModelPart};

/// What the installer tells when a language model or a vision projector it
/// installed is ready: the profile that names it starts its
/// server again. The core's `ProfileManager` is the one; a test gives a
/// fake.
pub trait ModelReady: Send + Sync {
    /// The model `model_id`, of `part` (language or vision), went from
    /// downloading to ready; `ready` holds the ids of every language and
    /// vision model that is ready now, that one included. Called outside
    /// the installer's lock, inside the async runtime.
    fn ready(&self, model_id: &str, part: ModelPart, ready: &[String]);
}

/// What the installer tells when it installed the last of the listening
/// models (the speech detector and the recognizer): the voice,
/// started before them on a first launch, opens its listening then, so
/// Jarvis hears his name without a restart (ADR-0080). The shell's voice
/// is the one; a test gives a fake.
pub trait ListeningReady: Send + Sync {
    /// Every listening model is ready, item `n` the last installed. Called
    /// outside the installer's lock, inside the async runtime.
    fn ready(&self);
}

/// Whether the voice can open whole: the installer read what is installed,
/// and every listening model and every voice of speech synthesis it lists
/// is ready.
pub(super) fn voice_ready(install: &ModelInstall) -> bool {
    let voice = |item: &jarvis_protocol::ModelItem| {
        matches!(item.part, ModelPart::Listening | ModelPart::Voice)
    };
    install.phase != InstallPhase::Checking
        && install.items.iter().any(voice)
        && install
            .items
            .iter()
            .filter(|item| voice(item))
            .all(|item| item.status == ModelItemStatus::Ready)
}

/// Whether item `n` is a listening model and every listening model is
/// ready.
pub(super) fn listening_ready(install: &ModelInstall, n: usize) -> bool {
    let listening = |item: &jarvis_protocol::ModelItem| item.part == ModelPart::Listening;
    install.items.get(n).is_some_and(listening)
        && install
            .items
            .iter()
            .filter(|item| listening(item))
            .all(|item| item.status == ModelItemStatus::Ready)
}

/// Item `n`'s id and part, and the ids of every language and vision model
/// that is ready, when `n` is one of those; else `None`.
pub(super) fn language_ready(
    install: &ModelInstall,
    n: usize,
) -> Option<(String, ModelPart, Vec<String>)> {
    let of_language = |part: ModelPart| matches!(part, ModelPart::Language | ModelPart::Vision);
    let item = install.items.get(n).filter(|item| of_language(item.part))?;
    let ready = install
        .items
        .iter()
        .filter(|item| of_language(item.part) && item.status == ModelItemStatus::Ready)
        .map(|item| item.model_id.clone())
        .collect();
    Some((item.model_id.clone(), item.part, ready))
}

//! What the installer tells when a language model is ready (JAR-253).

use jarvis_protocol::{ModelInstall, ModelItemStatus, ModelPart};

/// What the installer tells when a language model or a vision projector it
/// installed is ready (JAR-253): the profile that names it starts its
/// server again. The core's `ProfileManager` is the one; a test gives a
/// fake.
pub trait ModelReady: Send + Sync {
    /// The model `model_id`, of `part` (language or vision), went from
    /// downloading to ready; `ready` holds the ids of every language and
    /// vision model that is ready now, that one included. Called outside
    /// the installer's lock, inside the async runtime.
    fn ready(&self, model_id: &str, part: ModelPart, ready: &[String]);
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

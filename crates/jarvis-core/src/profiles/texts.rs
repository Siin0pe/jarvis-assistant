//! The notices' text, in the answers' language. A profile is named as the
//! settings screen names it, by its [`ProfileOrigin`]: a profile of the
//! catalogue by its model's name (« Qwen3.5-9B »), never its id (ADR-0087);
//! a model the user brought by its file name; a manual profile by the name
//! the user gave it in `config.toml`.

use std::collections::HashMap;
use std::fmt;

use crate::messages;
use jarvis_protocol::{Lang, ModelProfile, ModelProfileId, ProfileOrigin};

/// The name of a profile as the user knows it, the only name a notice says
/// (ADR-0087). Only [`shown`] makes one, so a catalogue id (« 8gb ») cannot
/// reach a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ShownName(String);

impl fmt::Display for ShownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name of `profile` the user knows, matching its [`ProfileOrigin`]
/// (`settings/model.ts` in the HUD): a profile of the catalogue by its
/// model's name (falling back to the model file stem, never its id); a model
/// the user brought by its file name without `.gguf`; a manual profile by
/// the name the user gave it.
pub(super) fn shown(
    profile: &ModelProfile,
    catalogue: &HashMap<ModelProfileId, String>,
) -> ShownName {
    ShownName(name_of(profile, catalogue))
}

/// The file name of `model` without its `.gguf` extension.
fn model_stem(model: &str) -> String {
    [".gguf", ".GGUF"]
        .iter()
        .find_map(|extension| model.strip_suffix(extension))
        .unwrap_or(model)
        .to_owned()
}

/// The text of [`shown`].
fn name_of(profile: &ModelProfile, catalogue: &HashMap<ModelProfileId, String>) -> String {
    match &profile.origin {
        ProfileOrigin::Catalogue { .. } => catalogue
            .get(&profile.name)
            .cloned()
            .unwrap_or_else(|| model_stem(&profile.model)),
        ProfileOrigin::Brought { .. } => model_stem(&profile.model),
        ProfileOrigin::Manual => profile.name.as_str().to_owned(),
    }
}

pub(super) fn stayed(lang: Lang, next: &ShownName, previous: &ShownName) -> String {
    messages::profile_stayed(lang, &next.0, &previous.0)
}

pub(super) fn neither(lang: Lang, next: &ShownName, previous: &ShownName) -> String {
    messages::profile_neither(lang, &next.0, &previous.0)
}

pub(super) fn not_recorded(lang: Lang, next: &ShownName) -> String {
    messages::profile_not_recorded(lang, &next.0)
}

pub(super) fn broken(lang: Lang) -> String {
    messages::profile_switch_failed(lang)
}

pub(super) fn restart_failed(lang: Lang, profile: &ShownName) -> String {
    messages::profile_restart_failed(lang, &profile.0)
}

pub(super) fn smaller_context(lang: Lang, profile: &ShownName, asked: u32) -> String {
    messages::profile_smaller_context(lang, &profile.0, &(asked / 1_024).to_string())
}

pub(super) fn start_failed(lang: Lang, profile: &ShownName) -> String {
    messages::profile_start_failed(lang, &profile.0)
}

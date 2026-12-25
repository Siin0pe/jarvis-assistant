//! The notices' text, in the answers' language. A profile is named as the
//! settings screen names it, by its [`ProfileOrigin`]: a profile of the
//! catalogue by its model's name (« Qwen3.5-9B »), never its id (ADR-0087);
//! a model the user brought by its file name; a manual profile by the name
//! the user gave it in `config.toml`.

use std::collections::HashMap;
use std::fmt;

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
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, je reste sur le modèle « {previous} »."
        ),
        Lang::En => {
            format!("The model “{next}” could not start, I am staying on “{previous}”.")
        }
    }
}

pub(super) fn neither(lang: Lang, next: &ShownName, previous: &ShownName) -> String {
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, et le modèle « {previous} » non plus."
        ),
        Lang::En => format!("Neither the model “{next}” nor “{previous}” could start."),
    }
}

pub(super) fn not_recorded(lang: Lang, next: &ShownName) -> String {
    match lang {
        Lang::Fr => {
            format!(
                "Je suis passé au modèle « {next} », mais je reprendrai l'ancien au prochain démarrage."
            )
        }
        Lang::En => {
            format!(
                "I switched to the model “{next}”, but I will be back on the old one at the next start."
            )
        }
    }
}

pub(super) fn broken(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Le changement de modèle a échoué.".to_owned(),
        Lang::En => "The model switch failed.".to_owned(),
    }
}

pub(super) fn restart_failed(lang: Lang, profile: &ShownName) -> String {
    match lang {
        Lang::Fr => format!("Le modèle « {profile} » n'a pas pu redémarrer."),
        Lang::En => format!("The model “{profile}” could not start again."),
    }
}

pub(super) fn smaller_context(lang: Lang, profile: &ShownName, asked: u32) -> String {
    let asked = asked / 1_024;
    match lang {
        Lang::Fr => format!(
            "Le modèle « {profile} » n'a pas démarré avec un contexte de {asked}k, je repars à 32k."
        ),
        Lang::En => format!(
            "The model “{profile}” did not start with a {asked}k context, I am back to 32k."
        ),
    }
}

pub(super) fn start_failed(lang: Lang, profile: &ShownName) -> String {
    match lang {
        Lang::Fr => format!("Le modèle « {profile} » n'a pas pu démarrer."),
        Lang::En => format!("The model “{profile}” could not start."),
    }
}

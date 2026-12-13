//! The notices' text, in the answers' language. A profile is named as the
//! settings screen names it: a profile of the catalogue by its model's name
//! (« Qwen3.5-9B »), never its id (ADR-0082), a profile written by hand by
//! its kind (« Léger », « Standard »).

use std::collections::HashMap;
use std::fmt;

use jarvis_protocol::{Lang, ModelProfile, ModelProfileId, ProfileKind};

/// The name of a profile as the user knows it, the only name a notice says
/// (ADR-0082). Only [`shown`] makes one, so an id (« 8gb ») cannot reach a
/// notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ShownName(String);

impl fmt::Display for ShownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name of `profile` the user knows: a profile of the catalogue by its
/// model's name, as `catalogue` gives it; a model the user brought by its file
/// name, without `.gguf`; any other by its kind's, with the profile's own name
/// beside it when that is not the kind's (`settings/model.ts` in the HUD).
pub(super) fn shown(
    lang: Lang,
    profile: &ModelProfile,
    catalogue: &HashMap<ModelProfileId, String>,
) -> ShownName {
    ShownName(name_of(lang, profile, catalogue))
}

/// The text of [`shown`].
fn name_of(
    lang: Lang,
    profile: &ModelProfile,
    catalogue: &HashMap<ModelProfileId, String>,
) -> String {
    if let Some(name) = catalogue.get(&profile.name) {
        return name.clone();
    }
    if profile.model_path.is_some() {
        let model = profile.model.as_str();
        let stem = [".gguf", ".GGUF"]
            .iter()
            .find_map(|extension| model.strip_suffix(extension))
            .unwrap_or(model);
        return stem.to_owned();
    }
    let (id, title) = match (profile.kind, lang) {
        (ProfileKind::Standard, _) => ("standard", "Standard"),
        (ProfileKind::Light, Lang::Fr) => ("light", "Léger"),
        (ProfileKind::Light, Lang::En) => ("light", "Light"),
    };
    let name = profile.name.as_str();
    if name == id {
        title.to_owned()
    } else {
        format!("{title} ({name})")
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

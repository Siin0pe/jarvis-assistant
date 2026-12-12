//! The notices' text, in the answers' language. A profile is named as the
//! settings screen names it (« Léger », « Standard »).

use jarvis_protocol::{Lang, ModelProfile, ProfileKind};

/// The name of `profile` the user knows: its kind's, with the profile's own
/// name beside it when that is not the kind's; a model the user brought by
/// its file name, without `.gguf` (`settings/model.ts` in the HUD).
pub(super) fn shown(lang: Lang, profile: &ModelProfile) -> String {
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

pub(super) fn stayed(lang: Lang, next: &ModelProfile, previous: &ModelProfile) -> String {
    let (next, previous) = (shown(lang, next), shown(lang, previous));
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, je reste sur le modèle « {previous} »."
        ),
        Lang::En => {
            format!("The model “{next}” could not start, I am staying on “{previous}”.")
        }
    }
}

pub(super) fn neither(lang: Lang, next: &ModelProfile, previous: &ModelProfile) -> String {
    let (next, previous) = (shown(lang, next), shown(lang, previous));
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, et le modèle « {previous} » non plus."
        ),
        Lang::En => format!("Neither the model “{next}” nor “{previous}” could start."),
    }
}

pub(super) fn not_recorded(lang: Lang, next: &ModelProfile) -> String {
    let next = shown(lang, next);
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

pub(super) fn restart_failed(lang: Lang, profile: &ModelProfile) -> String {
    let profile = shown(lang, profile);
    match lang {
        Lang::Fr => format!("Le modèle « {profile} » n'a pas pu redémarrer."),
        Lang::En => format!("The model “{profile}” could not start again."),
    }
}

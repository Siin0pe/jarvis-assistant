//! The notices' text, in the answers' language.

use jarvis_protocol::{Lang, ModelProfileId};

pub(super) fn stayed(lang: Lang, next: &ModelProfileId, previous: &ModelProfileId) -> String {
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, je reste sur le modèle « {previous} »."
        ),
        Lang::En => {
            format!("The model “{next}” could not start, I am staying on “{previous}”.")
        }
    }
}

pub(super) fn neither(lang: Lang, next: &ModelProfileId, previous: &ModelProfileId) -> String {
    match lang {
        Lang::Fr => format!(
            "Le modèle « {next} » n'a pas pu démarrer, et le modèle « {previous} » non plus."
        ),
        Lang::En => format!("Neither the model “{next}” nor “{previous}” could start."),
    }
}

pub(super) fn not_recorded(lang: Lang, next: &ModelProfileId) -> String {
    match lang {
        Lang::Fr => {
            format!("Je suis passé au modèle « {next} », mais je n'ai pas pu enregistrer ce choix.")
        }
        Lang::En => {
            format!("I switched to the model “{next}”, but could not save this choice.")
        }
    }
}

pub(super) fn broken(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Le changement de modèle a échoué.".to_owned(),
        Lang::En => "The model switch failed.".to_owned(),
    }
}

pub(super) fn restart_failed(lang: Lang, profile: &ModelProfileId) -> String {
    match lang {
        Lang::Fr => format!("Le modèle « {profile} » n'a pas pu redémarrer."),
        Lang::En => format!("The model “{profile}” could not start again."),
    }
}

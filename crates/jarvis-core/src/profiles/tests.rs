use jarvis_protocol::{Lang, ProfileOrigin};

use super::{HashMap, ModelProfile, ModelProfileId, texts};

fn profile(name: &str, origin: ProfileOrigin) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        origin,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

#[test]
fn each_notice_is_written_in_the_answers_language() {
    let none = HashMap::new();
    for (lang, stayed, neither, not_recorded, broken, start_failed) in [
        (
            Lang::Fr,
            "Le modèle « rapide » n'a pas pu démarrer, je reste sur le modèle « bureau ».",
            "Le modèle « rapide » n'a pas pu démarrer, et le modèle « bureau » non plus.",
            "Je suis passé au modèle « rapide », mais je reprendrai l'ancien au prochain démarrage.",
            "Le changement de modèle a échoué.",
            "Le modèle « rapide » n'a pas pu démarrer.",
        ),
        (
            Lang::En,
            "The model “rapide” could not start, I am staying on “bureau”.",
            "Neither the model “rapide” nor “bureau” could start.",
            "I switched to the model “rapide”, but I will be back on the old one at the next start.",
            "The model switch failed.",
            "The model “rapide” could not start.",
        ),
    ] {
        let fast = texts::shown(&profile("rapide", ProfileOrigin::Manual), &none);
        let desk = texts::shown(&profile("bureau", ProfileOrigin::Manual), &none);
        assert_eq!(texts::stayed(lang, &fast, &desk), stayed, "{lang:?}");
        assert_eq!(texts::neither(lang, &fast, &desk), neither, "{lang:?}");
        assert_eq!(texts::not_recorded(lang, &fast), not_recorded);
        assert_eq!(texts::broken(lang), broken, "{lang:?}");
        assert_eq!(texts::start_failed(lang, &fast), start_failed, "{lang:?}");
    }
}

#[test]
fn a_profile_is_named_by_its_origin_as_the_settings_screen_names_it() {
    let none = HashMap::new();
    let manual = profile("rapide", ProfileOrigin::Manual);
    assert_eq!(texts::shown(&manual, &none).to_string(), "rapide");

    let brought = ModelProfile {
        model: "Mistral-7B.Q4.gguf".to_owned(),
        ..profile(
            "custom-1",
            ProfileOrigin::Brought {
                model_path: "/home/me/Mistral-7B.Q4.gguf".to_owned(),
            },
        )
    };
    let shown = texts::shown(&brought, &none);
    assert_eq!(shown.to_string(), "Mistral-7B.Q4");
    assert_eq!(
        texts::restart_failed(Lang::Fr, &shown),
        "Le modèle « Mistral-7B.Q4 » n'a pas pu redémarrer."
    );
}

#[test]
fn a_profile_of_the_catalogue_is_named_by_its_model_never_its_id() {
    let catalogue = HashMap::from([
        (ModelProfileId::new("8gb"), "Qwen3.5-9B".to_owned()),
        (
            ModelProfileId::new("16gb-qwen4"),
            "Qwen4-35B-A3B".to_owned(),
        ),
    ]);
    for (name, model_id, model_file, expected) in [
        (
            "8gb",
            "qwen3.5-9b-q4-k-m",
            "Qwen3.5-9B-Q4_K_M.gguf",
            "Qwen3.5-9B",
        ),
        (
            "16gb-qwen4",
            "qwen4-35b-a3b-gsq-iq3-xxs",
            "Qwen4-35B-A3B.gguf",
            "Qwen4-35B-A3B",
        ),
    ] {
        let entry = ModelProfile {
            model: model_file.to_owned(),
            ..profile(
                name,
                ProfileOrigin::Catalogue {
                    model_id: model_id.to_owned(),
                    mmproj_id: None,
                },
            )
        };
        let shown = texts::shown(&entry, &catalogue).to_string();
        assert_eq!(shown, expected);
        assert!(!shown.contains("gb"), "{shown}");
        // Even without the catalogue map, never leaks the profile id.
        let fallback = texts::shown(&entry, &HashMap::new()).to_string();
        assert!(!fallback.contains("gb"), "{fallback}");
    }
}

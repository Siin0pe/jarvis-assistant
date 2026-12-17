use jarvis_protocol::ProfileKind;

use super::*;

fn profile(name: &str, kind: ProfileKind) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        kind,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: format!("{name}.gguf"),
        mmproj: None,
        model_id: None,
        mmproj_id: None,
        model_path: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

#[test]
fn each_notice_is_written_in_the_answers_language() {
    let none = HashMap::new();
    for (lang, stayed, neither, not_recorded, broken) in [
        (
            Lang::Fr,
            "Le modèle « Léger » n'a pas pu démarrer, je reste sur le modèle « Standard ».",
            "Le modèle « Léger » n'a pas pu démarrer, et le modèle « Standard » non plus.",
            "Je suis passé au modèle « Léger », mais je reprendrai l'ancien au prochain démarrage.",
            "Le changement de modèle a échoué.",
        ),
        (
            Lang::En,
            "The model “Light” could not start, I am staying on “Standard”.",
            "Neither the model “Light” nor “Standard” could start.",
            "I switched to the model “Light”, but I will be back on the old one at the next start.",
            "The model switch failed.",
        ),
    ] {
        let light = texts::shown(lang, &profile("light", ProfileKind::Light), &none);
        let standard = texts::shown(lang, &profile("standard", ProfileKind::Standard), &none);
        assert_eq!(texts::stayed(lang, &light, &standard), stayed, "{lang:?}");
        assert_eq!(texts::neither(lang, &light, &standard), neither, "{lang:?}");
        assert_eq!(texts::not_recorded(lang, &light), not_recorded);
        assert_eq!(texts::broken(lang), broken, "{lang:?}");
    }
}

#[test]
fn a_profile_is_named_as_the_settings_screen_names_it() {
    let none = HashMap::new();
    let fast = profile("rapide", ProfileKind::Light);
    assert_eq!(
        texts::shown(Lang::Fr, &fast, &none).to_string(),
        "Léger (rapide)"
    );
    let brought = ModelProfile {
        model: "Mistral-7B.Q4.gguf".to_owned(),
        model_path: Some("/home/me/Mistral-7B.Q4.gguf".to_owned()),
        ..profile("custom-1", ProfileKind::Standard)
    };
    let shown = texts::shown(Lang::Fr, &brought, &none);
    assert_eq!(shown.to_string(), "Mistral-7B.Q4");
    assert_eq!(
        texts::restart_failed(Lang::Fr, &shown),
        "Le modèle « Mistral-7B.Q4 » n'a pas pu redémarrer."
    );
}

#[test]
fn a_profile_of_the_catalogue_is_named_by_its_model_never_its_id() {
    // Never the kind with the id, such as « Léger (8gb) » (ADR-0087).
    let catalogue = HashMap::from([
        (ModelProfileId::new("8gb"), "Qwen3.5-9B".to_owned()),
        (
            ModelProfileId::new("16gb-qwen4"),
            "Qwen4-35B-A3B".to_owned(),
        ),
    ]);
    for (name, kind, model) in [
        ("8gb", ProfileKind::Light, "Qwen3.5-9B"),
        ("16gb-qwen4", ProfileKind::Standard, "Qwen4-35B-A3B"),
    ] {
        let shown = texts::shown(Lang::Fr, &profile(name, kind), &catalogue).to_string();
        assert_eq!(shown, model);
        assert!(!shown.contains("gb"), "{shown}");
    }
}

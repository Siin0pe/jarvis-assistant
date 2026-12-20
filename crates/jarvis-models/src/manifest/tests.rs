//! The manifest's rules, and the bundled `models.lock`.

use crate::voice::VoiceEngine;
use jarvis_protocol::Lang;

use super::*;

const DIGEST: &str = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";

#[test]
fn the_bundled_manifest_is_valid() {
    let manifest = Manifest::bundled().unwrap();
    assert_eq!(manifest.version, MANIFEST_VERSION);
    assert_ne!(manifest.models.len(), 0);
}

/// A valid manifest with one model, after replacing `old` with `new`.
fn manifest_with(old: &str, new: &str) -> Result<Manifest> {
    let text = format!(
        r#"
        version = 1
        [[models]]
        id = "silero-vad-v5"
        description = "VAD"
        license = "MIT"
        homepage = "https://example.com"
        [[models.files]]
        name = "silero_vad.onnx"
        url = "https://example.com/silero_vad.onnx"
        size = 10
        sha256 = "{DIGEST}"
        "#
    );
    assert!(text.contains(old), "{old:?} is not in the manifest");
    Manifest::from_toml(&text.replacen(old, new, 1))
}

#[test]
fn a_valid_manifest_is_read() {
    let manifest = manifest_with("", "").unwrap();
    let file = &manifest.models[0].files[0];
    assert_eq!(file.size, 10);
    assert_eq!(file.unpack, None);
    assert_eq!(file.sha256.to_string(), DIGEST);
}

#[test]
fn a_broken_rule_is_refused() {
    let cases = [
        ("version = 1", "version = 2"),
        ("id = \"silero-vad-v5\"", "id = \"../models\""),
        ("id = \"silero-vad-v5\"", "id = \"Silero\""),
        ("id = \"silero-vad-v5\"", "id = \"\""),
        (
            "name = \"silero_vad.onnx\"",
            "name = \"../silero_vad.onnx\"",
        ),
        ("name = \"silero_vad.onnx\"", "name = \".hidden\""),
        ("name = \"silero_vad.onnx\"", "name = \"model.\""),
        ("name = \"silero_vad.onnx\"", "name = \"NUL.txt\""),
        ("id = \"silero-vad-v5\"", "id = \"com1\""),
        ("id = \"silero-vad-v5\"", "id = \"vad.\""),
        ("name = \"silero_vad.onnx\"", "name = 'a\\b.onnx'"),
        ("https://example.com/silero", "http://example.com/silero"),
        ("https://example.com/silero", "file:///etc/silero"),
        ("https://example.com/silero", "not an address"),
        (
            "https://example.com/silero",
            "https://huggingface.co/a/b/resolve/main/silero",
        ),
        ("size = 10", "size = 0"),
        ("size = 10", "size = -1"),
        ("sha256 = \"", "sha256 = \"0"),
        ("license = \"MIT\"", "license = \"MIT\"\ncolor = \"red\""),
        ("size = 10", "size = 10\nunpack = \"zip\""),
    ];
    for (old, new) in cases {
        assert!(manifest_with(old, new).is_err(), "{new:?} accepted");
    }
}

#[test]
fn http_is_allowed_on_the_loopback_interface_only() {
    for host in ["127.0.0.1:8080", "localhost", "[::1]:9000"] {
        let url = format!("http://{host}/silero");
        assert!(
            manifest_with("https://example.com/silero", &url).is_ok(),
            "{url}"
        );
    }
}

#[test]
fn duplicates_and_an_archive_with_other_files_are_refused() {
    let model = "
        [[models]]
        id = \"a\"
        description = \"A\"
        license = \"MIT\"
        homepage = \"https://example.com\"
    ";
    let file = format!(
        "
        [[models.files]]
        name = \"a.onnx\"
        url = \"https://example.com/a.onnx\"
        size = 1
        sha256 = \"{DIGEST}\"
        "
    );
    let archive = format!("{file}unpack = \"tar_bz2\"\n");
    let cases = [
        format!("{model}{file}{model}{file}"),
        format!("{model}{file}{file}"),
        format!("{model}{file}{}", file.replace("a.onnx", "A.onnx")),
        format!("{model}{archive}{}", file.replace("a.onnx", "b.onnx")),
        model.to_owned(),
    ];
    for case in cases {
        let text = format!("version = 1\n{case}");
        assert!(Manifest::from_toml(&text).is_err(), "accepted:\n{text}");
    }
    let ok = format!("version = 1\n{model}{archive}");
    assert_eq!(
        Manifest::from_toml(&ok).unwrap().models[0].files[0].unpack,
        Some(Unpack::TarBz2)
    );
}

/// The model of `manifest_with` as a voice named `name`, with `app`
/// (a line, or nothing).
fn voice_model(app: &str, name: &str) -> Result<Manifest> {
    let homepage = "homepage = \"https://example.com\"";
    manifest_with(
        homepage,
        &format!(
            "{homepage}\n{app}\n[models.voice]\nname = \"{name}\"\nlang = \"en\"\nengine = \"pocket\"\nspeaker = 3"
        ),
    )
}

#[test]
fn the_voices_are_the_models_with_a_voice_table() {
    let manifest = voice_model("app = \"voice\"", "Ann").unwrap();
    let voices: Vec<_> = manifest
        .voices()
        .map(|(model, voice)| (model.id.as_str(), voice.lang, voice.speaker))
        .collect();
    assert_eq!(voices, [("silero-vad-v5", Lang::En, 3)]);
    assert_eq!(manifest_with("", "").unwrap().voices().count(), 0);
    // The settings show the name: a blank one is refused.
    assert!(voice_model("app = \"voice\"", " ").is_err());
}

#[test]
fn a_voice_is_always_one_the_application_installs() {
    // Listed in the settings, a voice nobody downloads could never be
    // chosen: without the part voice, the manifest is refused.
    assert!(matches!(
        voice_model("", "Ann"),
        Err(ModelsError::Invalid(reason)) if reason.contains("part voice")
    ));
    assert!(voice_model("app = \"language\"", "Ann").is_err());
    let homepage = "homepage = \"https://example.com\"";
    assert!(manifest_with(homepage, &format!("{homepage}\napp = \"voice\"")).is_err());
    assert!(manifest_with(homepage, &format!("{homepage}\napp = \"language\"")).is_ok());
    let manifest = Manifest::bundled().unwrap();
    for (model, _) in manifest.voices() {
        assert_eq!(model.app, Some(ModelPart::Voice), "{}", model.id);
    }
}

#[test]
fn the_bundled_manifest_speaks_pocket_in_each_language() {
    // ADR-0042, JAR-466: Pocket TTS speaks French (default estelle) and
    // English (default azelma), with multiple predefined voices per language.
    let manifest = Manifest::bundled().unwrap();
    let voices: Vec<_> = manifest
        .voices()
        .map(|(model, voice)| (model.id.as_str(), voice.lang, voice.engine))
        .collect();
    assert_eq!(
        voices,
        [
            ("pocket-tts-fr-estelle", Lang::Fr, VoiceEngine::Pocket),
            ("pocket-tts-fr-anna", Lang::Fr, VoiceEngine::Pocket),
            ("pocket-tts-fr-marius", Lang::Fr, VoiceEngine::Pocket),
            ("pocket-tts-fr-charles", Lang::Fr, VoiceEngine::Pocket),
            ("pocket-tts-en-azelma", Lang::En, VoiceEngine::Pocket),
            ("pocket-tts-en-eve", Lang::En, VoiceEngine::Pocket),
            ("pocket-tts-en-charles", Lang::En, VoiceEngine::Pocket),
            ("pocket-tts-en-marius", Lang::En, VoiceEngine::Pocket),
        ]
    );
}

#[test]
fn a_hugging_face_file_at_a_commit_is_read() {
    let pinned =
        "https://huggingface.co/a/b/resolve/ed5d745623472f97cfc2e6c2916ee248798fc5a8/silero";
    assert!(manifest_with("https://example.com/silero", pinned).is_ok());
}

#[test]
fn the_heavy_recognition_model_is_read_at_a_commit() {
    // sherpa-onnx exports Parakeet again under the same release asset:
    // only a commit keeps the files the digests name.
    let manifest = Manifest::bundled().unwrap();
    let heavy = manifest
        .model(jarvis_protocol::RecognitionModel::Heavy.model_id())
        .unwrap();
    for file in &heavy.files {
        let url = url::Url::parse(&file.url).unwrap();
        assert!(at_a_commit(&url), "{}", file.url);
    }
}

#[test]
fn a_model_is_found_by_id() {
    let manifest = Manifest::bundled().unwrap();
    let first = &manifest.models[0];
    assert_eq!(manifest.model(&first.id).unwrap(), first);
    assert!(matches!(
        manifest.model("no-such-model"),
        Err(ModelsError::UnknownModel(id)) if id == "no-such-model"
    ));
}

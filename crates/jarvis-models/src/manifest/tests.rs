//! The manifest's rules, and the bundled `models.lock`.
//!
//! The rules are not replayed when a list is read: the one the application
//! reads is built into it, so these tests refuse a wrong one in CI.

use std::collections::HashSet;

use crate::voice::VoiceEngine;
use jarvis_protocol::Lang;

use super::names::{Letters, portable_name};
use super::{
    MANIFEST_VERSION, Manifest, Model, ModelPart, ModelsError, Result, Unpack, allowed_url,
};

const DIGEST: &str = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";

/// What the types cannot express, or why `manifest` breaks it.
fn check(manifest: &Manifest) -> Result<(), String> {
    if manifest.version != MANIFEST_VERSION {
        return Err(format!(
            "version {} is not {MANIFEST_VERSION}",
            manifest.version
        ));
    }
    let mut ids = HashSet::new();
    for model in &manifest.models {
        let id = &model.id;
        // A model id is its folder's name: lowercase.
        if !portable_name(id, Letters::Lowercase) {
            return Err(format!(
                "model id {id:?} is not a portable lowercase folder name"
            ));
        }
        if !ids.insert(id.as_str()) {
            return Err(format!("model {id} is listed twice"));
        }
        check_model(model)?;
    }
    Ok(())
}

fn check_model(model: &Model) -> Result<(), String> {
    let id = &model.id;
    if model.files.is_empty() {
        return Err(format!("model {id} has no file"));
    }
    if model.files.len() > 1 && model.files.iter().any(|file| file.unpack.is_some()) {
        // An archive becomes the whole model folder: another file would be
        // lost when it is unpacked.
        return Err(format!(
            "model {id}: an archive must be the model's only file"
        ));
    }
    // A voice the settings list is one the application installs: a voice it
    // never downloads would be shown and never usable.
    if (model.app == Some(ModelPart::Voice)) != model.voice.is_some() {
        return Err(format!(
            "model {id}: the part voice goes with a [models.voice] table, and only it"
        ));
    }
    let mut names = HashSet::new();
    for file in &model.files {
        // A file name stays in its model's folder.
        if !portable_name(&file.name, Letters::AnyCase) {
            return Err(format!(
                "model {id}: file name {:?} is not a portable file name",
                file.name
            ));
        }
        // Without case: `Tokens.txt` and `tokens.txt` are one file on
        // Windows and macOS.
        if !names.insert(file.name.to_ascii_lowercase()) {
            return Err(format!("model {id}: {} is listed twice", file.name));
        }
        check_url(id, &file.url)?;
        if file.size == 0 {
            return Err(format!("model {id}: {} is empty", file.name));
        }
    }
    if model
        .voice
        .as_ref()
        .is_some_and(|voice| voice.name.trim().is_empty())
    {
        return Err(format!("model {id}: the voice has no name"));
    }
    Ok(())
}

fn check_url(id: &str, url: &str) -> Result<(), String> {
    let parsed =
        url::Url::parse(url).map_err(|err| format!("model {id}: address {url:?}: {err}"))?;
    if !allowed_url(&parsed) {
        return Err(format!("model {id}: address {url:?} is not https"));
    }
    if parsed.host_str() == Some("huggingface.co") && !at_a_commit(&parsed) {
        return Err(format!(
            "model {id}: address {url:?} is not pinned to a commit"
        ));
    }
    Ok(())
}

/// A Hugging Face file read at a commit (`<repo>/resolve/<40 hex>/<file>`):
/// a branch moves when the repository is exported again, and the file
/// would no longer match its digest.
fn at_a_commit(url: &url::Url) -> bool {
    let mut segments = url.path_segments().into_iter().flatten();
    segments.any(|segment| segment == "resolve")
        && segments.next().is_some_and(|commit| {
            commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// `text` read, then held to the rules.
fn checked(text: &str) -> Result<Manifest, String> {
    let manifest = Manifest::from_toml(text).map_err(|err| err.to_string())?;
    check(&manifest)?;
    Ok(manifest)
}

/// Asserts that `text` is read, and that the rule saying `reason` refuses it.
fn assert_breaks(text: &str, reason: &str) {
    let manifest = Manifest::from_toml(text).unwrap();
    let refused = check(&manifest).expect_err(text);
    assert!(refused.contains(reason), "{refused:?} for:\n{text}");
}

#[test]
fn the_bundled_manifest_is_valid() {
    let manifest = Manifest::bundled().unwrap();
    assert_eq!(check(&manifest), Ok(()));
    assert_ne!(manifest.models.len(), 0);
}

/// A valid manifest with one model, after replacing `old` with `new`.
fn manifest_with(old: &str, new: &str) -> String {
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
    text.replacen(old, new, 1)
}

#[test]
fn a_valid_manifest_is_read() {
    let manifest = checked(&manifest_with("", "")).unwrap();
    let file = &manifest.models[0].files[0];
    assert_eq!(file.size, 10);
    assert_eq!(file.unpack, None);
    assert_eq!(file.sha256.to_string(), DIGEST);
}

#[test]
fn a_broken_rule_is_refused() {
    let id = "id = \"silero-vad-v5\"";
    let name = "name = \"silero_vad.onnx\"";
    let url = "https://example.com/silero";
    let bad_id = "portable lowercase folder name";
    let bad_name = "portable file name";
    let cases = [
        ("version = 1", "version = 2", "version 2 is not 1"),
        (id, "id = \"../models\"", bad_id),
        (id, "id = \"Silero\"", bad_id),
        (id, "id = \"\"", bad_id),
        (id, "id = \"com1\"", bad_id),
        (id, "id = \"vad.\"", bad_id),
        (name, "name = \"../silero_vad.onnx\"", bad_name),
        (name, "name = \".hidden\"", bad_name),
        (name, "name = \"model.\"", bad_name),
        (name, "name = \"NUL.txt\"", bad_name),
        (name, "name = 'a\\b.onnx'", bad_name),
        (url, "http://example.com/silero", "is not https"),
        (url, "file:///etc/silero", "is not https"),
        (url, "not an address", "relative URL without a base"),
        (
            url,
            "https://huggingface.co/a/b/resolve/main/silero",
            "not pinned to a commit",
        ),
        ("size = 10", "size = 0", "is empty"),
    ];
    for (old, new, reason) in cases {
        assert_breaks(&manifest_with(old, new), reason);
    }
}

#[test]
fn a_text_that_is_not_a_manifest_is_not_read() {
    let cases = [
        ("size = 10", "size = -1"),
        ("sha256 = \"", "sha256 = \"0"),
        ("license = \"MIT\"", "license = \"MIT\"\ncolor = \"red\""),
        ("size = 10", "size = 10\nunpack = \"zip\""),
    ];
    for (old, new) in cases {
        let read = Manifest::from_toml(&manifest_with(old, new));
        assert!(
            matches!(read, Err(ModelsError::Parse(_))),
            "{new:?} accepted"
        );
    }
}

#[test]
fn http_is_allowed_on_the_loopback_interface_only() {
    for host in ["127.0.0.1:8080", "localhost", "[::1]:9000"] {
        let url = format!("http://{host}/silero");
        assert!(
            checked(&manifest_with("https://example.com/silero", &url)).is_ok(),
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
        (
            format!("{model}{file}{model}{file}"),
            "model a is listed twice",
        ),
        (format!("{model}{file}{file}"), "a.onnx is listed twice"),
        (
            format!("{model}{file}{}", file.replace("a.onnx", "A.onnx")),
            "A.onnx is listed twice",
        ),
        (
            format!("{model}{archive}{}", file.replace("a.onnx", "b.onnx")),
            "only file",
        ),
        // `files` is not optional: a model without one says so.
        (format!("{model}files = []\n"), "has no file"),
    ];
    for (case, reason) in cases {
        assert_breaks(&format!("version = 1\n{case}"), reason);
    }
    assert!(Manifest::from_toml(&format!("version = 1\n{model}")).is_err());
    let ok = format!("version = 1\n{model}{archive}");
    assert_eq!(
        checked(&ok).unwrap().models[0].files[0].unpack,
        Some(Unpack::TarBz2)
    );
}

/// The model of `manifest_with` as a voice named `name`, with `app`
/// (a line, or nothing).
fn voice_model(app: &str, name: &str) -> String {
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
    let manifest = checked(&voice_model("app = \"voice\"", "Ann")).unwrap();
    let voices: Vec<_> = manifest
        .voices()
        .map(|(model, voice)| (model.id.as_str(), voice.lang, voice.speaker))
        .collect();
    assert_eq!(voices, [("silero-vad-v5", Lang::En, 3)]);
    assert_eq!(checked(&manifest_with("", "")).unwrap().voices().count(), 0);
    // The settings show the name: a blank one is refused.
    assert_breaks(
        &voice_model("app = \"voice\"", " "),
        "the voice has no name",
    );
}

#[test]
fn a_voice_is_always_one_the_application_installs() {
    // Listed in the settings, a voice nobody downloads could never be
    // chosen: without the part voice, the manifest is refused.
    assert_breaks(&voice_model("", "Ann"), "part voice");
    assert_breaks(&voice_model("app = \"language\"", "Ann"), "part voice");
    let homepage = "homepage = \"https://example.com\"";
    let with_app = |app: &str| manifest_with(homepage, &format!("{homepage}\napp = \"{app}\""));
    assert_breaks(&with_app("voice"), "part voice");
    assert!(checked(&with_app("language")).is_ok());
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
    assert!(checked(&manifest_with("https://example.com/silero", pinned)).is_ok());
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

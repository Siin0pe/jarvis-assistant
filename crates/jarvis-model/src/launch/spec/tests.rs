//! Tests of `LaunchSpec`: the files of a profile, by name or by
//! `models.lock` id, and the arguments.

use super::{LaunchSpec, ModelProfile, Path, ProfileError, ServerRole};
use jarvis_protocol::{
    ModelProfileId, PROJECTOR_PLACE, ProfileOrigin, ProjectorPlace, ScreenReading,
};

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: Some("mmproj.gguf".into()),
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

fn models() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("model.gguf"), b"").unwrap();
    std::fs::write(dir.path().join("mmproj.gguf"), b"").unwrap();
    dir
}

fn spec(profile: &ModelProfile, dir: &Path) -> Result<LaunchSpec, ProfileError> {
    LaunchSpec::new(
        ServerRole::Chat,
        profile,
        ScreenReading::Fast,
        Path::new("llama-server.exe"),
        dir,
        "k3y".into(),
    )
}

fn args(spec: &LaunchSpec) -> Vec<String> {
    spec.args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
    args.windows(2)
        .any(|pair| pair[0] == flag && pair[1] == value)
}

#[test]
fn a_server_that_reads_texts_takes_no_setting_of_the_answers() {
    let dir = models();
    let profile = ModelProfile {
        mmproj: None,
        ctx_size: 2_048,
        ..profile()
    };
    let spec = LaunchSpec::new(
        ServerRole::Embeddings,
        &profile,
        ScreenReading::Fast,
        Path::new("llama-server.exe"),
        dir.path(),
        "k3y".into(),
    )
    .unwrap();
    let args = args(&spec);
    assert!(args.contains(&"--embeddings".to_owned()), "{args:?}");
    assert!(has_pair(&args, "--host", "127.0.0.1"));
    for flag in ["--ctx-size", "--batch-size", "--ubatch-size"] {
        assert!(has_pair(&args, flag, "2048"), "{args:?}");
    }
    assert!(!args.contains(&"--jinja".to_owned()), "{args:?}");
}

#[test]
fn builds_the_spec_settings() {
    let dir = models();
    let spec = spec(&profile(), dir.path()).unwrap();
    let args = args(&spec);
    assert!(has_pair(&args, "--host", "127.0.0.1"));
    assert!(has_pair(&args, "--port", "8080"));
    assert!(has_pair(&args, "--ctx-size", "32768"));
    assert!(has_pair(&args, "--cache-type-k", "q8_0"));
    assert!(has_pair(&args, "--cache-type-v", "q8_0"));
    assert!(has_pair(&args, "--flash-attn", "on"));
    assert!(args.contains(&"--jinja".to_owned()));
    assert!(args.contains(&"--no-webui".to_owned()));
    let model = dir.path().join("model.gguf");
    assert!(has_pair(&args, "--model", &model.to_string_lossy()));
    assert!(args.contains(&"--mmproj".to_owned()));
    assert_eq!(spec.base_url, jarvis_protocol::LOCAL_MODEL_SERVER);
}

#[test]
fn leaves_gpu_layers_to_llama_server() {
    let dir = models();
    let args = args(&spec(&profile(), dir.path()).unwrap());
    for flag in ["-ngl", "--gpu-layers", "--n-gpu-layers", "--fit"] {
        assert!(!args.contains(&flag.to_owned()), "{flag} passed");
    }
}

#[test]
fn runs_the_vision_projector_and_moe_cache_fit_on_the_gpu() {
    let dir = models();
    let args = args(&spec(&profile(), dir.path()).unwrap());
    // The default screen reading follows this place (ADR-0242).
    assert_eq!(PROJECTOR_PLACE, ProjectorPlace::Gpu);
    assert!(args.contains(&"--mmproj-offload".to_owned()));
    assert!(!args.contains(&"--no-mmproj-offload".to_owned()));
    assert!(args.contains(&"--moe-cache-fit".to_owned()));
    assert!(!args.contains(&"--fit-target".to_owned()));
}

#[test]
fn each_screen_reading_bounds_an_image_by_its_tokens() {
    let dir = models();
    for (reading, tokens) in [
        (ScreenReading::Fast, "512"),
        (ScreenReading::Precise, "1280"),
    ] {
        let spec = LaunchSpec::new(
            ServerRole::Chat,
            &profile(),
            reading,
            Path::new("llama-server.exe"),
            dir.path(),
            "k3y".into(),
        )
        .unwrap();
        let args = args(&spec);
        assert!(has_pair(&args, "--image-max-tokens", tokens), "{reading:?}");
    }
}

#[test]
fn serves_four_turns_at_once_with_the_full_context() {
    let dir = models();
    let args = args(&spec(&profile(), dir.path()).unwrap());
    assert!(has_pair(&args, "--parallel", "4"));
    assert!(args.contains(&"--kv-unified".to_owned()));
    assert!(has_pair(&args, "--ctx-size", "32768"));
}

#[test]
fn shapes_the_log_lines_the_filter_reads() {
    let dir = models();
    let args = args(&spec(&profile(), dir.path()).unwrap());
    assert!(args.contains(&"--log-prefix".to_owned()));
    assert!(args.contains(&"--no-log-timestamps".to_owned()));
    assert!(has_pair(&args, "--log-colors", "off"));
}

#[test]
fn keeps_the_key_out_of_the_command_line_and_debug() {
    let dir = models();
    let spec = spec(&profile(), dir.path()).unwrap();
    assert!(!args(&spec).iter().any(|arg| arg.contains("k3y")));
    assert!(!format!("{spec:?}").contains("k3y"));
}

/// Where the installer wrote the model: `<models>/<id>/`.
fn installed(dir: &Path, id: &str, files: &[&str]) {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    for file in files {
        std::fs::write(dir.join(id).join(file), b"").unwrap();
    }
}

#[test]
fn reads_the_files_of_a_profile_from_its_models_lock_folder() {
    let dir = tempfile::tempdir().unwrap();
    installed(dir.path(), "qwen-4b", &["model.gguf", "mmproj.gguf"]);
    let mut profile = profile();
    profile.origin = ProfileOrigin::Catalogue {
        model_id: "qwen-4b".into(),
        mmproj_id: None,
    };
    let args = args(&spec(&profile, dir.path()).unwrap());
    let folder = dir.path().join("qwen-4b");
    assert!(has_pair(
        &args,
        "--model",
        &folder.join("model.gguf").to_string_lossy()
    ));
    // The projector is in the model's folder when it has no id of its own.
    assert!(has_pair(
        &args,
        "--mmproj",
        &folder.join("mmproj.gguf").to_string_lossy()
    ));
}

#[test]
fn reads_the_projector_from_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    installed(dir.path(), "qwen-4b", &["model.gguf"]);
    installed(dir.path(), "qwen-4b-vision", &["mmproj.gguf"]);
    let mut profile = profile();
    profile.origin = ProfileOrigin::Catalogue {
        model_id: "qwen-4b".into(),
        mmproj_id: Some("qwen-4b-vision".into()),
    };
    let args = args(&spec(&profile, dir.path()).unwrap());
    let projector = dir.path().join("qwen-4b-vision").join("mmproj.gguf");
    assert!(has_pair(&args, "--mmproj", &projector.to_string_lossy()));
}

#[test]
fn a_profile_with_an_id_does_not_read_the_models_folder_itself() {
    // The files sit at the models folder's root, where a profile without an
    // id reads them, not in the id's folder: the model is missing, and the
    // launch says so.
    let dir = models();
    let mut profile = profile();
    profile.origin = ProfileOrigin::Catalogue {
        model_id: "qwen-4b".into(),
        mmproj_id: None,
    };
    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::MissingFile(
            dir.path().join("qwen-4b").join("model.gguf")
        ))
    );
}

#[test]
fn refuses_an_id_that_leaves_the_models_folder() {
    let dir = models();
    for id in ["", ".", "..", "../x", "a/b", "a\\b", "c:", "/etc"] {
        let mut profile = profile();
        profile.origin = ProfileOrigin::Catalogue {
            model_id: id.into(),
            mmproj_id: None,
        };
        assert_eq!(
            spec(&profile, dir.path()),
            Err(ProfileError::BadModelId(id.into())),
            "{id:?}"
        );
        let mut profile = self::profile();
        profile.origin = ProfileOrigin::Catalogue {
            model_id: "qwen-4b".into(),
            mmproj_id: Some(id.into()),
        };
        assert_eq!(
            spec(&profile, dir.path()),
            Err(ProfileError::BadModelId(id.into())),
            "{id:?} as a projector"
        );
    }
}

#[test]
fn mmproj_is_optional() {
    let dir = models();
    let mut profile = profile();
    profile.mmproj = None;
    let args = args(&spec(&profile, dir.path()).unwrap());
    assert!(!args.contains(&"--mmproj".to_owned()));
    assert!(!args.contains(&"--mmproj-offload".to_owned()));
    assert!(!args.contains(&"--no-mmproj-offload".to_owned()));
    assert!(!args.contains(&"--image-max-tokens".to_owned()));
}

#[test]
fn refuses_a_base_url_with_a_query_or_a_fragment() {
    let dir = models();
    for url in [
        "http://127.0.0.1:8080?x=1",
        "http://127.0.0.1:8080?",
        "http://127.0.0.1:8080#x",
        "http://127.0.0.1:8080#",
    ] {
        let mut profile = profile();
        profile.base_url = url.into();
        assert!(
            matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
            "{url:?} accepted"
        );
    }
}

#[test]
fn refuses_a_base_url_with_a_password() {
    let dir = models();
    let mut profile = profile();
    // An empty user name: only the password check can refuse it.
    profile.base_url = "http://:secret@127.0.0.1:8080".into();
    assert!(
        matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
        "a base url with a password was accepted"
    );
}

#[test]
fn refuses_a_model_name_that_is_a_folder() {
    let dir = models();
    std::fs::create_dir(dir.path().join("folder.gguf")).unwrap();
    let mut profile = profile();
    profile.model = "folder.gguf".into();
    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::MissingFile(dir.path().join("folder.gguf")))
    );
}

#[test]
fn refuses_a_mmproj_name_that_leaves_the_models_folder() {
    let dir = models();
    let mut profile = profile();
    profile.mmproj = Some("../mmproj.gguf".into());
    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::BadFileName("../mmproj.gguf".into()))
    );
}

#[test]
fn checks_the_local_flag_before_the_context_size() {
    let dir = models();
    let mut profile = profile();
    profile.local = false;
    profile.ctx_size = 0;
    assert!(
        matches!(spec(&profile, dir.path()), Err(ProfileError::NotLocal(_))),
        "a profile that is both remote and empty reported the second fault"
    );
}

#[test]
fn refuses_a_profile_that_is_not_local() {
    let dir = models();
    let mut profile = profile();
    profile.local = false;
    assert!(matches!(
        spec(&profile, dir.path()),
        Err(ProfileError::NotLocal(_))
    ));
}

#[test]
fn refuses_any_other_base_url() {
    let dir = models();
    for url in [
        "http://0.0.0.0:8080",
        "http://localhost:8080",
        "http://192.168.1.2:8080",
        "https://127.0.0.1:8080",
        "http://127.0.0.1",
        "http://127.0.0.1:0",
        "http://127.0.0.1:8080/v1",
        "http://user@127.0.0.1:8080",
        "not a url",
    ] {
        let mut profile = profile();
        profile.base_url = url.into();
        assert!(
            matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
            "{url} accepted"
        );
    }
}

#[test]
fn accepts_a_trailing_slash() {
    let dir = models();
    let mut profile = profile();
    profile.base_url = format!("{}/", jarvis_protocol::LOCAL_MODEL_SERVER);
    assert_eq!(
        spec(&profile, dir.path()).unwrap().base_url,
        jarvis_protocol::LOCAL_MODEL_SERVER
    );
}

#[test]
fn refuses_file_names_that_leave_the_models_folder() {
    let dir = models();
    for name in [
        "",
        ".",
        "..",
        "../model.gguf",
        "sub/model.gguf",
        r"sub\model.gguf",
        r"C:\model.gguf",
        "C:model.gguf",
    ] {
        let mut profile = profile();
        profile.model = name.into();
        assert!(
            matches!(
                spec(&profile, dir.path()),
                Err(ProfileError::BadFileName(_))
            ),
            "{name:?} accepted"
        );
    }
}

#[test]
fn refuses_a_missing_model_file() {
    let dir = models();
    let mut profile = profile();
    profile.mmproj = Some("absent.gguf".into());
    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::MissingFile(dir.path().join("absent.gguf")))
    );
}

#[test]
fn refuses_a_zero_context() {
    let dir = models();
    let mut profile = profile();
    profile.ctx_size = 0;
    assert_eq!(spec(&profile, dir.path()), Err(ProfileError::ZeroContext));
}

#[test]
fn a_brought_gguf_is_read_where_it_is_never_copied() {
    // The file keeps its place on the user's disk, outside the
    // models folder; the profile's `model` name does not matter then.
    let dir = tempfile::tempdir().unwrap();
    let mine = tempfile::tempdir().unwrap();
    let file = mine.path().join("mon-modele.gguf");
    std::fs::write(&file, b"GGUF").unwrap();
    let mut profile = profile();
    profile.model = "mon-modele.gguf".into();
    profile.origin = ProfileOrigin::Brought {
        model_path: file.to_string_lossy().into_owned(),
    };

    let spec = spec(&profile, dir.path()).unwrap();

    assert!(has_pair(&args(&spec), "--model", &file.to_string_lossy()));
    assert!(!args(&spec).contains(&"--mmproj".to_owned()));
}

#[test]
fn a_brought_gguf_that_is_not_absolute_is_refused() {
    let dir = models();
    let mut profile = profile();
    profile.origin = ProfileOrigin::Brought {
        model_path: "models/mine.gguf".into(),
    };

    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::BadModelPath("models/mine.gguf".into()))
    );
}

#[test]
fn a_brought_gguf_that_is_gone_is_missing() {
    let dir = models();
    let gone = dir.path().join("gone.gguf");
    let mut profile = profile();
    profile.origin = ProfileOrigin::Brought {
        model_path: gone.to_string_lossy().into_owned(),
    };

    assert_eq!(
        spec(&profile, dir.path()),
        Err(ProfileError::MissingFile(gone))
    );
}

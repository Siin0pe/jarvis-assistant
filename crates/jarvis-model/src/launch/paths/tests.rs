//! The names of the model files' rule, tested alone.

use super::{Path, ProfileError, folder, is_plain, model_file};

#[test]
fn a_plain_name_is_one_name() {
    for name in ["model.gguf", "mmproj-1.gguf", "a"] {
        assert!(is_plain(name), "{name:?} refused");
    }
    for name in ["", ".", "..", "../x", "a/b", "a\\b", "c:", "/etc"] {
        assert!(!is_plain(name), "{name:?} accepted");
    }
}

#[test]
fn an_id_makes_a_folder_under_the_models_folder() {
    let dir = Path::new("models");
    assert_eq!(folder(dir, None), Ok(dir.to_owned()));
    assert_eq!(folder(dir, Some("qwen-4b")), Ok(dir.join("qwen-4b")));
    assert_eq!(
        folder(dir, Some("../x")),
        Err(ProfileError::BadModelId("../x".to_owned()))
    );
}

#[test]
fn a_missing_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        model_file(dir.path(), "absent.gguf"),
        Err(ProfileError::MissingFile(dir.path().join("absent.gguf")))
    );
}

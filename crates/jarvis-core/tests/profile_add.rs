//! A GGUF file the user brings (`profile.add`, JAR-265): checked by the
//! core, kept where it is, recorded beside the catalogue, and choosable by
//! `profile.select`. With the protocol's mock server and profile store.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{EventBus, ProfileManager, Profiles};
use jarvis_protocol::mock::{MockModelServer, MockProfileStore};
use jarvis_protocol::{
    CUSTOM_PROFILE, CommandError, Lang, ModelProfile, ModelProfileId, ProfileKind,
};

struct Setup {
    manager: ProfileManager,
    store: Arc<MockProfileStore>,
    dir: tempfile::TempDir,
}

fn manager() -> Setup {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![ModelProfile {
            name: ModelProfileId::new("8gb"),
            kind: ProfileKind::Light,
            base_url: "http://127.0.0.1:8080".into(),
            model: "8gb.gguf".into(),
            mmproj: None,
            model_id: Some("fake-8gb".into()),
            mmproj_id: None,
            model_path: None,
            ctx_size: 32_768,
            local: true,
        }],
        None,
    ));
    let manager = ProfileManager::new(
        server,
        store.clone(),
        store.saved(),
        EventBus::new(),
        Lang::En,
    )
    .unwrap();
    Setup {
        manager,
        store,
        dir: tempfile::tempdir().unwrap(),
    }
}

/// A file of `bytes` in the test's folder.
fn file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The path as the core records it: canonical, so a temporary folder that is
/// itself a link (macOS's `/var`) reads the same.
fn canonical(path: &Path) -> String {
    text(&soft_canonicalize::soft_canonicalize(path).unwrap())
}

#[tokio::test]
async fn a_brought_gguf_becomes_the_custom_profile_read_where_it_is() {
    let s = manager();
    let path = file(s.dir.path(), "mon-modele.gguf", b"GGUF\x03\x00\x00\x00");

    let profile = s.manager.add(&text(&path)).await.unwrap();

    assert_eq!(profile.name.as_str(), CUSTOM_PROFILE);
    assert_eq!(profile.model, "mon-modele.gguf");
    assert_eq!(
        profile.model_path.as_deref(),
        Some(canonical(&path).as_str())
    );
    assert!(profile.model_id.is_none());
    // The file is where the user left it, not copied.
    assert!(path.is_file());
    // It sits beside the catalogue, in the manager and in the file.
    let names: Vec<_> = s
        .manager
        .all()
        .into_iter()
        .map(|known| known.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["8gb", CUSTOM_PROFILE]);
    assert_eq!(
        s.store.custom_model().as_deref(),
        Some(canonical(&path).as_str())
    );

    // `profile.select` chooses it, as any other profile.
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while s.manager.active().name.as_str() != CUSTOM_PROFILE {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the custom profile never became active");
    assert_eq!(
        s.store.active().as_ref().map(ModelProfileId::as_str),
        Some(CUSTOM_PROFILE)
    );
}

#[tokio::test]
async fn a_file_that_is_not_a_gguf_is_refused_and_nothing_is_recorded() {
    let s = manager();
    let path = file(s.dir.path(), "notes.gguf", b"Pas un modele.");

    let error = s.manager.add(&text(&path)).await.unwrap_err();

    assert_eq!(error, CommandError::NotAGguf { path: text(&path) });
    assert_eq!(s.store.custom_model(), None);
    let names: Vec<_> = s
        .manager
        .all()
        .into_iter()
        .map(|known| known.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["8gb"]);
}

#[tokio::test]
async fn a_path_that_is_not_absolute_or_not_a_file_is_refused() {
    let s = manager();

    let relative = s.manager.add("models/mine.gguf").await.unwrap_err();
    assert!(matches!(relative, CommandError::InvalidArgument { .. }));

    let missing = s.dir.path().join("absent.gguf");
    let missing = s.manager.add(&text(&missing)).await.unwrap_err();
    assert!(matches!(missing, CommandError::InvalidArgument { .. }));

    let folder = s.dir.path().join("folder.gguf");
    fs::create_dir(&folder).unwrap();
    let folder = s.manager.add(&text(&folder)).await.unwrap_err();
    assert!(matches!(folder, CommandError::InvalidArgument { .. }));

    assert_eq!(s.store.custom_model(), None);
}

#[tokio::test]
async fn bringing_another_file_replaces_the_custom_profile() {
    let s = manager();
    let first = file(s.dir.path(), "premier.gguf", b"GGUF\x02\x00\x00\x00");
    let second = file(s.dir.path(), "second.gguf", b"GGUF\x03\x00\x00\x00");

    s.manager.add(&text(&first)).await.unwrap();
    s.manager.add(&text(&second)).await.unwrap();

    let custom: Vec<_> = s
        .manager
        .all()
        .into_iter()
        .filter(|known| known.name.as_str() == CUSTOM_PROFILE)
        .collect();
    assert_eq!(custom.len(), 1, "one brought model at a time");
    assert_eq!(custom[0].model, "second.gguf");
    assert_eq!(
        s.store.custom_model().as_deref(),
        Some(canonical(&second).as_str())
    );
}

#[tokio::test]
async fn the_header_decides_not_the_name_or_the_first_letters() {
    let s = manager();
    for (name, bytes) in [
        ("empty.gguf", &b""[..]),
        ("magic-only.gguf", b"GGUF"),
        ("truncated.gguf", b"GGUF\x03\x00"),
        ("version-0.gguf", b"GGUF\x00\x00\x00\x00"),
        ("version-1.gguf", b"GGUF\x01\x00\x00\x00"),
        ("version-4.gguf", b"GGUF\x04\x00\x00\x00"),
        ("lowercase.gguf", b"gguf\x03\x00\x00\x00"),
        ("big-endian.gguf", b"GGUF\x00\x00\x00\x03"),
    ] {
        let path = file(s.dir.path(), name, bytes);
        let error = s.manager.add(&text(&path)).await.unwrap_err();
        assert_eq!(
            error,
            CommandError::NotAGguf { path: text(&path) },
            "{name}"
        );
    }
    // A real header under another name is a GGUF all the same.
    let odd = file(s.dir.path(), "model.bin", b"GGUF\x03\x00\x00\x00rest");
    assert!(s.manager.add(&text(&odd)).await.is_ok());
    assert_eq!(
        s.store.custom_model().as_deref(),
        Some(canonical(&odd).as_str())
    );
}

#[tokio::test]
async fn the_recorded_path_is_canonical_through_dots_and_links() {
    let s = manager();
    let real = file(s.dir.path(), "real.gguf", b"GGUF\x03\x00\x00\x00");
    let folder = s.dir.path().join("sub");
    fs::create_dir(&folder).unwrap();
    let dotted = folder.join("..").join("real.gguf");

    let profile = s.manager.add(&text(&dotted)).await.unwrap();

    assert_eq!(
        profile.model_path.as_deref(),
        Some(canonical(&real).as_str())
    );
    assert_eq!(profile.model, "real.gguf");
    assert_eq!(
        s.store.custom_model().as_deref(),
        Some(canonical(&real).as_str())
    );

    #[cfg(unix)]
    {
        let link = s.dir.path().join("link.gguf");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let profile = s.manager.add(&text(&link)).await.unwrap();
        // The link's target is what the server will read, never the link.
        assert_eq!(
            profile.model_path.as_deref(),
            Some(canonical(&real).as_str())
        );
        assert_eq!(profile.model, "real.gguf");
    }
}

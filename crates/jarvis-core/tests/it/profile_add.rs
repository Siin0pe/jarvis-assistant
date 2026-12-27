//! A GGUF file the user brings (`profile.add`): checked by the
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
    CUSTOM_PROFILE, CommandError, Event, EventEnvelope, Lang, Mib, ModelFileError, ModelFileHead,
    ModelFiles, ModelProfile, ModelProfileId, NoticeLevel, ProfileOrigin, Theme,
};
use tokio::sync::broadcast;

/// Reads a model file from the disk, as the models' adapter does: the core
/// reads it only through this port.
#[derive(Debug)]
struct Disk;

impl ModelFiles for Disk {
    fn head(&self, path: &str, len: usize) -> Result<ModelFileHead, ModelFileError> {
        use std::io::Read as _;
        let file = soft_canonicalize::soft_canonicalize(path)
            .map_err(|_unresolved| ModelFileError::Unresolved)?;
        if !file.is_file() {
            return Err(ModelFileError::NotAFile);
        }
        let mut bytes = Vec::new();
        fs::File::open(&file)
            .and_then(|open| open.take(len as u64).read_to_end(&mut bytes))
            .map_err(|_unreadable| ModelFileError::Unreadable)?;
        let size = fs::metadata(&file)
            .map_err(|_unreadable| ModelFileError::Unreadable)?
            .len();
        Ok(ModelFileHead {
            canonical: file.to_string_lossy().into_owned(),
            bytes,
            size: jarvis_protocol::Bytes::new(size),
        })
    }
}

struct Setup {
    manager: ProfileManager,
    server: Arc<MockModelServer>,
    store: Arc<MockProfileStore>,
    events: broadcast::Receiver<EventEnvelope>,
    dir: tempfile::TempDir,
}

fn manager() -> Setup {
    let setup = without_reader();
    setup.manager.model_files(Arc::new(Disk));
    setup
}

/// The manager before the assembly gives it a reader of model files.
fn without_reader() -> Setup {
    let server = Arc::new(MockModelServer::default());
    let store = Arc::new(MockProfileStore::new(
        vec![ModelProfile {
            name: ModelProfileId::new("8gb"),
            origin: ProfileOrigin::Catalogue {
                model_id: "fake-8gb".into(),
                mmproj_id: None,
            },
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
            model: "8gb.gguf".into(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        }],
        None,
    ));
    let bus = EventBus::with_theme_and_language(Theme::default(), Lang::En);
    let events = bus.subscribe();
    let manager =
        ProfileManager::new(server.clone(), store.clone(), store.saved(), bus).unwrap();
    Setup {
        manager,
        server,
        store,
        events,
        dir: tempfile::tempdir().unwrap(),
    }
}

/// The next `profile.changed` or `notice` event on the bus, within 5 s.
async fn next_outcome(events: &mut broadcast::Receiver<EventEnvelope>) -> Event {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let envelope = events.recv().await.expect("bus closed");
            if matches!(
                envelope.event,
                Event::ProfileChanged { .. } | Event::Notice { .. }
            ) {
                return envelope.event;
            }
        }
    })
    .await
    .expect("no profile outcome event")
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

    let added = s.manager.add(&text(&path)).await.unwrap();
    assert!(!added.exceeds_card);
    let profile = added.profile;

    assert_eq!(profile.name.as_str(), CUSTOM_PROFILE);
    assert_eq!(profile.model, "mon-modele.gguf");
    assert_eq!(
        profile.origin,
        ProfileOrigin::Brought {
            model_path: canonical(&path),
        }
    );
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
    // Recorded last, once the profile is active: waiting for the active
    // profile would read the store before it is written.
    tokio::time::timeout(Duration::from_secs(2), async {
        while s.store.active().as_ref().map(ModelProfileId::as_str) != Some(CUSTOM_PROFILE) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the custom profile was never recorded");
    assert_eq!(s.manager.active().name.as_str(), CUSTOM_PROFILE);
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

/// Waits for the switch under way to be over: `profile.changed` comes first.
async fn switch_over(manager: &ProfileManager) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while manager.switching() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the switch never ended");
}

#[tokio::test]
async fn another_file_chosen_before_jarvis_wakes_is_the_one_started() {
    let s = manager();
    let first = file(s.dir.path(), "premier.gguf", b"GGUF\x03\x00\x00\x00");
    let second = file(s.dir.path(), "second.gguf", b"GGUF\x03\x00\x00\x00");
    let custom = ModelProfileId::new(CUSTOM_PROFILE);
    s.manager.sleep();

    for path in [&first, &second] {
        s.manager.add(&text(path)).await.unwrap();
        s.manager.select(&custom).await.unwrap();
    }
    s.manager.start().await.unwrap();

    assert_eq!(s.server.starts(), [custom]);
    assert_eq!(s.manager.active().model, "second.gguf");
}

#[tokio::test]
async fn another_file_chosen_while_the_server_runs_restarts_it() {
    let mut s = manager();
    let first = file(s.dir.path(), "premier.gguf", b"GGUF\x03\x00\x00\x00");
    let second = file(s.dir.path(), "second.gguf", b"GGUF\x03\x00\x00\x00");
    let custom = ModelProfileId::new(CUSTOM_PROFILE);
    let changed = Event::ProfileChanged {
        profile: custom.clone(),
    };

    for path in [&first, &second] {
        s.manager.add(&text(path)).await.unwrap();
        s.manager.select(&custom).await.unwrap();
        assert_eq!(next_outcome(&mut s.events).await, changed);
        switch_over(&s.manager).await;
    }

    assert_eq!(s.server.starts(), [custom.clone(), custom]);
    assert_eq!(s.manager.active().model, "second.gguf");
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

    let profile = s.manager.add(&text(&dotted)).await.unwrap().profile;

    assert_eq!(
        profile.origin.brought_path(),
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
        let profile = s.manager.add(&text(&link)).await.unwrap().profile;
        // The link's target is what the server will read, never the link.
        assert_eq!(
            profile.origin.brought_path(),
            Some(canonical(&real).as_str())
        );
        assert_eq!(profile.model, "real.gguf");
    }
}

#[tokio::test]
async fn without_a_file_reader_a_brought_model_is_refused() {
    let s = without_reader();
    let path = file(s.dir.path(), "m.gguf", b"GGUF\x03\x00\x00\x00");
    // No reader given: nothing is read, nothing recorded, the call refused.
    let refused = s.manager.add(&text(&path)).await;
    assert!(
        matches!(refused, Err(CommandError::InvalidArgument { .. })),
        "{refused:?}"
    );
    assert_eq!(s.manager.all().len(), 1, "no custom profile was added");
}

#[tokio::test]
async fn one_part_of_a_split_model_is_refused_and_a_whole_one_is_not() {
    let s = manager();
    for name in [
        "Qwen3-32B-Q4_K_M-00001-of-00002.gguf",
        "Qwen3-32B-Q4_K_M-00002-of-00002.gguf",
        "MODELE-00003-OF-00010.GGUF",
    ] {
        let path = file(s.dir.path(), name, b"GGUF\x03\x00\x00\x00");
        let error = s.manager.add(&text(&path)).await.unwrap_err();
        assert_eq!(
            error,
            CommandError::SplitGguf { path: text(&path) },
            "{name}"
        );
    }
    assert_eq!(s.store.custom_model(), None);
    // One part of one is the whole model; a name that only looks alike is
    // no part.
    for name in [
        "seul-00001-of-00001.gguf",
        "version-2-of-3.gguf",
        "modele-0001-of-0002.gguf",
    ] {
        let path = file(s.dir.path(), name, b"GGUF\x03\x00\x00\x00");
        assert!(s.manager.add(&text(&path)).await.is_ok(), "{name}");
    }
}

#[tokio::test]
async fn a_file_larger_than_the_card_holds_is_accepted_with_exceeds_card() {
    let s = manager();
    // 1,025 MiB card less FIT_FREE_MIB (1,024 MiB) leaves a 1 MiB threshold.
    s.manager.card_memory(Some(Mib::new(1_025)));
    let mut bytes = b"GGUF\x03\x00\x00\x00".to_vec();
    bytes.resize(1_024 * 1_024 + 1, 0);
    let path = file(s.dir.path(), "gros.gguf", &bytes);

    let added = s.manager.add(&text(&path)).await.unwrap();

    assert!(added.exceeds_card);
    assert_eq!(added.profile.name.as_str(), CUSTOM_PROFILE);
    assert_eq!(
        s.store.custom_model().as_deref(),
        Some(canonical(&path).as_str())
    );

    // At the threshold, no warning is flagged.
    bytes.truncate(1_024 * 1_024);
    let fits = file(s.dir.path(), "juste.gguf", &bytes);
    assert!(!s.manager.add(&text(&fits)).await.unwrap().exceeds_card);

    // The card's memory unknown: no warning is flagged.
    s.manager.card_memory(None);
    assert!(!s.manager.add(&text(&path)).await.unwrap().exceeds_card);
}

#[tokio::test]
async fn a_large_brought_model_starts_when_the_server_loads_it() {
    let mut s = manager();
    s.manager.card_memory(Some(Mib::new(1_025)));
    let mut bytes = b"GGUF\x03\x00\x00\x00".to_vec();
    bytes.resize(1_024 * 1_024 + 1, 0);
    let path = file(s.dir.path(), "gros.gguf", &bytes);

    assert!(s.manager.add(&text(&path)).await.unwrap().exceeds_card);
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();

    assert_eq!(
        next_outcome(&mut s.events).await,
        Event::ProfileChanged {
            profile: ModelProfileId::new(CUSTOM_PROFILE),
        }
    );
    assert_eq!(s.manager.active().name.as_str(), CUSTOM_PROFILE);
    assert_eq!(s.server.starts(), [ModelProfileId::new(CUSTOM_PROFILE)]);
}

#[tokio::test]
async fn a_large_brought_model_that_fails_to_start_falls_back_with_a_notice() {
    let mut s = manager();
    s.manager.card_memory(Some(Mib::new(1_025)));
    let mut bytes = b"GGUF\x03\x00\x00\x00".to_vec();
    bytes.resize(1_024 * 1_024 + 1, 0);
    let path = file(s.dir.path(), "gros.gguf", &bytes);

    assert!(s.manager.add(&text(&path)).await.unwrap().exceeds_card);
    s.server.fail_profile(ModelProfileId::new(CUSTOM_PROFILE));
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();

    let Event::Notice { notice } = next_outcome(&mut s.events).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.spoken);
    assert_eq!(
        notice.text,
        "The model “gros” could not start, I am staying on “8gb”."
    );
    assert_eq!(s.manager.active().name.as_str(), "8gb");
    assert_eq!(s.store.active(), None);
    assert_eq!(
        s.server.starts(),
        [
            ModelProfileId::new(CUSTOM_PROFILE),
            ModelProfileId::new("8gb"),
        ]
    );
}

#[tokio::test]
async fn a_failed_brought_model_does_not_launch_an_uninstalled_previous_profile() {
    let mut s = manager();
    s.manager
        .awaiting_install(Arc::new(|profile| profile.name.as_str() == "8gb"));
    s.manager.card_memory(Some(Mib::new(1_025)));
    let mut bytes = b"GGUF\x03\x00\x00\x00".to_vec();
    bytes.resize(1_024 * 1_024 + 1, 0);
    let path = file(s.dir.path(), "gros.gguf", &bytes);

    assert!(s.manager.add(&text(&path)).await.unwrap().exceeds_card);
    s.server.fail_profile(ModelProfileId::new(CUSTOM_PROFILE));
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();

    let Event::Notice { notice } = next_outcome(&mut s.events).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.spoken);
    assert_eq!(notice.text, "The model “gros” could not start.");
    // The health relay stays held: it does not add « the model has stopped ».
    assert!(s.manager.switching());
    assert_eq!(s.server.starts(), [ModelProfileId::new(CUSTOM_PROFILE)]);
    assert_eq!(s.manager.active().name.as_str(), "8gb");
    assert_eq!(s.store.active(), None);
}

#[tokio::test]
async fn a_brought_model_that_fails_at_the_first_launch_is_named() {
    let mut s = manager();
    let path = file(s.dir.path(), "gros.gguf", b"GGUF\x03\x00\x00\x00");
    // The first-launch journey: the choice is recorded, nothing starts yet.
    s.manager.sleep();
    s.manager.add(&text(&path)).await.unwrap();
    s.server.fail_profile(ModelProfileId::new(CUSTOM_PROFILE));
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();
    assert_eq!(
        next_outcome(&mut s.events).await,
        Event::ProfileChanged {
            profile: ModelProfileId::new(CUSTOM_PROFILE),
        }
    );

    s.manager.start().await.unwrap_err();

    let Event::Notice { notice } = next_outcome(&mut s.events).await else {
        panic!("a notice was expected");
    };
    assert_eq!(notice.text, "The model “gros” could not start.");
    assert!(s.manager.switching());
}

#[tokio::test]
async fn a_brought_model_that_starts_leaves_the_health_relay_free() {
    let s = manager();
    let path = file(s.dir.path(), "petit.gguf", b"GGUF\x03\x00\x00\x00");
    s.manager.sleep();
    s.manager.add(&text(&path)).await.unwrap();
    s.manager
        .select(&ModelProfileId::new(CUSTOM_PROFILE))
        .await
        .unwrap();

    s.manager.start().await.unwrap();

    // A later crash of this model is still told.
    assert!(!s.manager.switching());
}

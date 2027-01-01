//! What the system or a shell runs by itself (ADR-0240), on the real
//! resolver: a change to it is asked, reading it is not.

use std::path::Path;

use jarvis_protocol::PermissionReason;

use super::parent_tests::machine;
use super::startup_places;

#[test]
fn the_shells_files_are_startup_places_on_every_system() {
    let places = startup_places();
    for name in [
        ".bashrc",
        ".bash_profile",
        ".profile",
        ".zshrc",
        ".zprofile",
        "fish",
    ] {
        assert!(
            places.iter().any(|place| Path::new(place).ends_with(name)),
            "{name}: {places:?}"
        );
    }
}

#[test]
fn what_this_system_runs_by_itself_is_a_startup_place() {
    let expected: &[&str] = if cfg!(windows) {
        &["PowerShell", "WindowsPowerShell"]
    } else if cfg!(target_os = "linux") {
        &["autostart", "systemd/user", "environment.d"]
    } else if cfg!(target_os = "macos") {
        &["Library/LaunchAgents"]
    } else {
        &[]
    };
    let places = startup_places();
    for name in expected {
        assert!(
            places.iter().any(|place| Path::new(place).ends_with(name)),
            "{name}: {places:?}"
        );
    }
}

/// `session/.bashrc` is a file to create, `documents/PowerShell` a folder that
/// does not exist yet: both are guarded before they exist.
#[tokio::test]
async fn a_change_to_a_startup_place_is_asked() {
    let machine = machine();
    for path in [
        "session/.bashrc",
        "session/.BASHRC",
        "documents/PowerShell",
        "documents/PowerShell/profile.ps1",
        "music/../documents/powershell/Modules/a.psm1",
        // Moving the parent takes the profiles along.
        "documents",
    ] {
        let (card, _) = machine
            .review("files.delete", &machine.dir.join(path))
            .await;
        let card = card.unwrap_or_else(|| panic!("no card for {path}"));
        assert_eq!(
            card.calls[0].reason,
            Some(PermissionReason::ProtectedFolder),
            "{path}"
        );
    }
}

#[tokio::test]
async fn reading_or_searching_a_startup_place_is_not_asked() {
    let machine = machine();
    for path in ["session/.bashrc", "documents", "documents/PowerShell"] {
        let (card, _) = machine.review("files.tree", &machine.dir.join(path)).await;
        assert_eq!(card, None, "{path}");
    }
}

#[tokio::test]
async fn a_change_beside_a_startup_place_is_not_asked() {
    let machine = machine();
    for path in [
        "session/.bashrc-notes",
        "documents/PowerShell notes.txt",
        "documents/letter.txt",
    ] {
        let (card, _) = machine
            .review("files.delete", &machine.dir.join(path))
            .await;
        assert_eq!(card, None, "{path}");
    }
}

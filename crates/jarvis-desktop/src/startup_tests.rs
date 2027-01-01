//! What the system or a shell runs by itself (ADR-0240), on the real folders
//! of this computer.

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
            places.iter().any(|place| place.ends_with(name)),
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
            places.iter().any(|place| place.ends_with(name)),
            "{name}: {places:?}"
        );
    }
}

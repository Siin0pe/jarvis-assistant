//! The file system, as the permission gate needs it: canonical
//! paths, the protected folders of this system by default, and what it runs
//! by itself.

use std::io;
use std::path::PathBuf;

use jarvis_core::{PathLookup, PathResolver};

mod shells;
mod spelling;

/// Resolves paths on the real file system with `soft-canonicalize`: links
/// followed, dangling ones included (a link to a file to create in a
/// protected folder resolves into it), a path that does not exist yet
/// resolved through its nearest existing folder, and on Windows the usual
/// `C:\…` form rather than `\\?\C:\…` (its `dunce` feature). The text is
/// taken as written; a dictated folder segment resolves only under
/// [`PathLookup::SpokenFolders`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct SystemPaths;

/// `path` as written, with a dictated folder resolved under `lookup`.
fn resolved(path: &str, lookup: PathLookup) -> io::Result<PathBuf> {
    let path = spelling::matched_name(PathBuf::from(path), lookup);
    // A relative path would depend on Jarvis's working folder.
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path is not absolute",
        ));
    }
    Ok(path)
}

impl PathResolver for SystemPaths {
    fn canonicalize(&self, path: &str, lookup: PathLookup) -> io::Result<String> {
        soft_canonicalize::soft_canonicalize(resolved(path, lookup)?)?
            .into_string()
            .map_err(|_not_utf8| {
                io::Error::new(io::ErrorKind::InvalidData, "the path is not UTF-8")
            })
    }

    fn holds_entries(&self, path: &str) -> io::Result<bool> {
        // Without the `/` or `/.` at its end, which would follow a link.
        let path: PathBuf = resolved(path, PathLookup::Exact)?.components().collect();
        let filled = match std::fs::read_dir(&path) {
            // One entry that cannot be read is still an entry.
            Ok(mut entries) => entries.next().is_some(),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::NotADirectory | io::ErrorKind::NotFound
                ) =>
            {
                false
            }
            Err(err) => return Err(err),
        };
        // A junction of Windows is one too.
        if filled && std::fs::symlink_metadata(&path)?.is_symlink() {
            return Err(io::Error::other(
                "it is a link to another folder, which is not empty",
            ));
        }
        Ok(filled)
    }
}

/// The protected folders of this system when `permissions.toml` does not
/// exist yet (spec §6.6, ADR-0240): a path in one is asked every time. The
/// data folder is not one of them: the gate refuses it in any case.
pub(crate) fn default_protected_folders() -> Vec<String> {
    system::protected_folders(dirs::home_dir().as_deref())
        .into_iter()
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect()
}

/// The files and folders this system or a shell runs by itself, at the
/// session's start or when a terminal opens (ADR-0240): a change to one is
/// asked every time.
pub(crate) fn startup_places() -> Vec<String> {
    dirs::home_dir()
        .map_or_default(|home| system::startup_places(&home))
        .into_iter()
        .map(|place| place.to_string_lossy().into_owned())
        .collect()
}

// One module per system (ADR-0234): the protected folders of each, and what
// it runs by itself.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use self::linux as system;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use self::macos as system;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod other;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
use self::other as system;

#[cfg(test)]
mod case_change_tests;
#[cfg(test)]
pub(crate) mod parent_tests;
#[cfg(test)]
mod spoken_folder_tests;
#[cfg(test)]
mod startup_tests;

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use jarvis_core::{EventBus, PermissionGate, PlanFacts, PlanGate, Verdict};
    use jarvis_protocol::{
        Command, Event, Lang, PermissionReason, PermissionSettings, PluginId, ToolAsk, ToolCall,
        ToolCallId, ToolEffect, ToolPolicy, TurnId, UserDecision,
    };

    use super::*;

    fn canonical(path: &Path) -> PathBuf {
        soft_canonicalize::soft_canonicalize(path).unwrap()
    }

    #[test]
    fn resolves_an_existing_path_and_a_file_to_create() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        std::fs::create_dir(dir.join("sub")).unwrap();

        let through_dots = dir.join("sub").join("..").join("sub");
        assert_eq!(
            SystemPaths
                .canonicalize(through_dots.to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            dir.join("sub").to_string_lossy()
        );
        let new_file = dir.join("sub").join("new").join("a.txt");
        assert_eq!(
            SystemPaths
                .canonicalize(new_file.to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            new_file.to_string_lossy()
        );
    }

    #[test]
    fn refuses_a_relative_path_and_resolves_a_climb() {
        assert!(
            SystemPaths
                .canonicalize("a.txt", PathLookup::Exact)
                .is_err()
        );
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        let climb = dir.join("missing").join("..").join("x");
        assert_eq!(
            SystemPaths
                .canonicalize(climb.to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            dir.join("x").to_string_lossy()
        );
    }

    #[test]
    fn a_folder_name_or_quoted_path_is_not_resolved() {
        for text in [
            "bureau",
            "mon bureau/notes.txt",
            "Documents/notes.txt",
            "« dossier personnel »",
            "~",
            "clé USB",
            "\"/tmp/notes.txt\"",
        ] {
            assert!(
                SystemPaths.canonicalize(text, PathLookup::Exact).is_err(),
                "{text}"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_in_the_wrong_case_is_kept_as_written() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        std::fs::create_dir(dir.join("Notes")).unwrap();
        let wrong = dir.join("notes").join("a.txt");
        assert_eq!(
            SystemPaths
                .canonicalize(wrong.to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            wrong.to_string_lossy()
        );
    }

    #[test]
    fn only_a_folder_with_something_in_it_holds_entries() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        std::fs::create_dir(dir.join("empty")).unwrap();
        std::fs::create_dir_all(dir.join("full").join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        for (name, holds) in [
            ("empty", false),
            ("full", true),
            ("a.txt", false),
            ("missing", false),
        ] {
            assert_eq!(
                SystemPaths
                    .holds_entries(dir.join(name).to_str().unwrap())
                    .unwrap(),
                holds,
                "{name}"
            );
        }
    }

    /// Links the folder `at` to `target`; on Windows by a junction, which,
    /// unlike a symbolic link, needs no special right.
    pub(super) fn link_folder(target: &Path, at: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, at).unwrap();
        #[cfg(windows)]
        {
            let made = std::process::Command::new("cmd")
                .args(["/D", "/C", "mklink", "/J"])
                .args([at, target])
                .output()
                .unwrap();
            assert!(made.status.success(), "{made:?}");
        }
    }

    #[test]
    fn a_link_to_a_filled_folder_is_not_deleted_as_that_folder() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        std::fs::create_dir_all(dir.join("archive").join("sub")).unwrap();
        std::fs::create_dir(dir.join("empty")).unwrap();
        link_folder(&dir.join("archive"), &dir.join("photos"));
        link_folder(&dir.join("empty"), &dir.join("nothing"));
        let holds = |name: &str| SystemPaths.holds_entries(dir.join(name).to_str().unwrap());
        let mut written = vec!["photos", "photos/", "photos/."];
        if cfg!(windows) {
            written.extend(["photos\\", "PHOTOS"]);
        }
        for name in written {
            assert!(holds(name).is_err(), "{name}");
        }
        // The folder itself, and one below a link, are the ones named.
        assert!(holds("archive").unwrap());
        assert!(!holds("photos/sub").unwrap());
        assert!(!holds("nothing").unwrap());
        assert!(dir.join("archive").join("sub").exists());
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_link() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        std::fs::create_dir(dir.join("real")).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let through_link = dir.join("link").join("a.txt");
        assert_eq!(
            SystemPaths
                .canonicalize(through_link.to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            dir.join("real").join("a.txt").to_string_lossy()
        );
    }

    /// A link to a file that does not exist yet resolves to its target:
    /// checking the link's own path would let a tool write into a protected
    /// folder through it.
    #[cfg(unix)]
    #[test]
    fn follows_a_dangling_link_to_its_target() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        std::fs::create_dir(dir.join("protected")).unwrap();
        std::os::unix::fs::symlink(dir.join("protected").join("new.txt"), dir.join("link"))
            .unwrap();
        assert_eq!(
            SystemPaths
                .canonicalize(dir.join("link").to_str().unwrap(), PathLookup::Exact)
                .unwrap(),
            dir.join("protected").join("new.txt").to_string_lossy()
        );
    }

    #[cfg(windows)]
    #[test]
    fn protects_the_windows_system_folders() {
        let folders = default_protected_folders();
        let windows = std::env::var("SystemRoot").unwrap();
        assert!(
            folders.iter().any(|f| f.eq_ignore_ascii_case(&windows)),
            "{folders:?}"
        );
        assert!(
            folders
                .iter()
                .any(|f| Path::new(f).ends_with(r"AppData\Roaming\Microsoft")),
            "{folders:?}"
        );
    }

    /// Records nothing: the gate below changes no setting.
    #[derive(Debug)]
    pub(super) struct NoStore;

    impl jarvis_protocol::PermissionStore for NoStore {
        fn save(
            &self,
            _: &jarvis_protocol::PermissionSettings,
        ) -> Result<(), jarvis_protocol::StoreError> {
            Ok(())
        }
    }

    /// `files.write`, which runs with no card.
    fn files_write() -> ToolPolicy {
        ToolPolicy {
            name: "files.write".to_owned(),
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            confirm_when: None,
            shallow: false,
            summary: None,
            paths: vec!["/path".to_owned()],
            path_lookup: None,
            ids: Vec::new(),
            always_allow_by: None,
            content_by: None,
            untrusted_output: false,
            opens: Vec::new(),
            slow: None,
            receipt: None,
            suggestion: None,
            label: None,
            card: Vec::new(),
        }
    }

    /// The real resolver keeps the given case for a file to create
    /// (`.SSH/authorized_keys`, `.ssh` existing or not): the gate still asks
    /// for it, even with a tool that runs with no card, as Windows and macOS
    /// would write into `.ssh`; refused on the card, it does not run.
    #[tokio::test]
    async fn a_file_to_create_in_a_protected_folder_is_asked_whatever_the_case() {
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        let ssh = dir.join(".ssh");
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let gate = PermissionGate::new(
            bus,
            std::sync::Arc::new(SystemPaths),
            std::sync::Arc::new(NoStore),
            jarvis_core::OwnFolders {
                data: dir.join("data").to_str().unwrap(),
                models: dir.join("models").to_str().unwrap(),
                installation: &[],
            },
            PermissionSettings {
                revision: 0,
                rules: Vec::new(),
                protected_folders: vec![ssh.to_string_lossy().into_owned()],
                forbidden_folders: Vec::new(),
                folder_deletion: false,
            },
            Arc::new(jarvis_plugins::known_services()),
        )
        .unwrap();
        let plugin = PluginId::new("jarvis.files");
        gate.register(&plugin, vec![files_write()]);
        let write = |path: PathBuf| ToolCall {
            id: ToolCallId::new("call"),
            plugin_id: plugin.clone(),
            tool: "files.write".to_owned(),
            arguments: serde_json::json!({ "path": path.to_str().unwrap() }),
            decision: None,
            summary: None,
            label: None,
        };
        let attack = dir.join(".SSH").join("authorized_keys");
        for exists in [false, true] {
            if exists {
                std::fs::create_dir(&ssh).unwrap();
            }
            let review = tokio::spawn({
                let gate = gate.clone();
                let call = write(attack.clone());
                async move {
                    gate.review(
                        &TurnId::new("turn"),
                        vec![call],
                        &PlanFacts {
                            lang: Lang::Fr,
                            untrusted_sources: &[],
                            settings_now: &std::collections::HashMap::new(),
                            plugins_off: &std::collections::HashMap::new(),
                            named: &std::collections::HashMap::new(),
                            earlier_ids: &[],
                            found: &[],
                        },
                        &tokio_util::sync::CancellationToken::new(),
                    )
                    .await
                }
            });
            let plan = loop {
                if let Event::PermissionRequest { request } = events.recv().await.unwrap().event {
                    break request.plan;
                }
            };
            assert_eq!(
                plan.calls[0].reason,
                Some(PermissionReason::ProtectedFolder),
                "exists: {exists}, {plan:?}"
            );
            gate.try_handle(Command::PermissionDecide {
                plan_id: plan.id.clone(),
                decision: UserDecision::Deny,
                rejected: Vec::new(),
            })
            .await
            .unwrap();
            let reviewed = review.await.unwrap();
            assert_eq!(
                reviewed[0].verdict,
                Verdict::UserRefused,
                "exists: {exists}, {reviewed:?}"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn protects_the_linux_system_folders_and_keys() {
        let folders = default_protected_folders();
        for expected in ["/etc", "/boot", "/usr", "/var/lib", "/root"] {
            assert!(folders.iter().any(|f| f == expected), "{folders:?}");
        }
        assert!(
            folders
                .iter()
                .any(|folder| Path::new(folder).ends_with(".gnupg")),
            "{folders:?}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn protects_the_macos_system_folders_and_keys() {
        let folders = default_protected_folders();
        for expected in ["/System", "/Library", "/usr", "/private/etc"] {
            assert!(folders.iter().any(|f| f == expected), "{folders:?}");
        }
        for ends in ["Library/Keychains", ".gnupg"] {
            assert!(
                folders
                    .iter()
                    .any(|folder| Path::new(folder).ends_with(ends)),
                "{folders:?}"
            );
        }
    }

    #[test]
    fn protects_the_users_ssh_folder() {
        let folders = default_protected_folders();
        assert!(
            folders
                .iter()
                .any(|folder| Path::new(folder).ends_with(".ssh")),
            "{folders:?}"
        );
    }
}

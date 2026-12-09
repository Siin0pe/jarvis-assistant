//! The file system, as the permission gate needs it (JAR-8): canonical
//! paths, and the protected folders of this system by default.

use std::io;
use std::path::Path;

use jarvis_core::PathResolver;

/// Resolves paths on the real file system with `soft-canonicalize`: links
/// followed, dangling ones included (a link to a file to create in a
/// protected folder resolves into it), a path that does not exist yet
/// resolved through its nearest existing folder, and on Windows the usual
/// `C:\…` form rather than `\\?\C:\…` (its `dunce` feature).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct SystemPaths;

impl PathResolver for SystemPaths {
    fn canonicalize(&self, path: &str) -> io::Result<String> {
        // A relative path would depend on Jarvis's working folder.
        if !Path::new(path).is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the path is not absolute",
            ));
        }
        soft_canonicalize::soft_canonicalize(path)?
            .into_os_string()
            .into_string()
            .map_err(|_not_utf8| {
                io::Error::new(io::ErrorKind::InvalidData, "the path is not UTF-8")
            })
    }
}

/// The protected folders of this system when `permissions.toml` does not
/// exist yet (spec §6.6, ADR-0028): a path in one is asked every time. The
/// data folder is not one of them: the gate refuses it in any case.
pub(crate) fn default_protected_folders() -> Vec<String> {
    system::protected_folders(dirs::home_dir().as_deref())
        .into_iter()
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect()
}

/// Windows: the system folders the spec lists, from the Known Folders API
/// (`SHGetKnownFolderPath`) rather than from environment variables, which
/// any parent process can change, and the user's `.ssh`. A folder this
/// system lacks (no 32-bit `Program Files` on 32-bit Windows) is left out.
#[cfg(windows)]
mod system {
    use std::path::{Path, PathBuf};

    use known_folders::{KnownFolder, get_known_folder_path};

    pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            KnownFolder::Windows,
            KnownFolder::ProgramFiles,
            KnownFolder::ProgramFilesX86,
            KnownFolder::ProgramData,
        ]
        .into_iter()
        .filter_map(get_known_folder_path)
        .collect();
        if let Some(roaming) = get_known_folder_path(KnownFolder::RoamingAppData) {
            folders.push(roaming.join("Microsoft"));
        }
        folders.extend(home.map(|home| home.join(".ssh")));
        folders
    }
}

/// Linux: the system's configuration, boot files and programs, the
/// packages' state, root's home, and the user's SSH and GnuPG keys
/// (decided 2026-12-06, JAR-122). `/bin`, `/sbin` and `/lib` may be links
/// into `/usr`: the gate resolves them.
#[cfg(target_os = "linux")]
mod system {
    use std::path::{Path, PathBuf};

    pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            "/etc", "/boot", "/usr", "/bin", "/sbin", "/lib", "/var/lib", "/root",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = home {
            folders.extend([home.join(".ssh"), home.join(".gnupg")]);
        }
        folders
    }
}

/// macOS: the system, its shared libraries and configuration, the
/// programs, the user's keychains, and their SSH and GnuPG keys (decided
/// 2026-12-06, JAR-122). `/etc` is a link to `/private/etc`.
#[cfg(target_os = "macos")]
mod system {
    use std::path::{Path, PathBuf};

    pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            "/System",
            "/Library",
            "/usr",
            "/bin",
            "/sbin",
            "/private/etc",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = home {
            folders.extend([
                home.join("Library").join("Keychains"),
                home.join(".ssh"),
                home.join(".gnupg"),
            ]);
        }
        folders
    }
}

/// Any other system: the user's `.ssh` only.
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod system {
    use std::path::{Path, PathBuf};

    pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
        home.map(|home| home.join(".ssh")).into_iter().collect()
    }
}

#[cfg(test)]
mod parent_tests;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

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
                .canonicalize(through_dots.to_str().unwrap())
                .unwrap(),
            dir.join("sub").to_string_lossy()
        );
        let new_file = dir.join("sub").join("new").join("a.txt");
        assert_eq!(
            SystemPaths
                .canonicalize(new_file.to_str().unwrap())
                .unwrap(),
            new_file.to_string_lossy()
        );
    }

    #[test]
    fn refuses_a_relative_path_and_resolves_a_climb() {
        assert!(SystemPaths.canonicalize("a.txt").is_err());
        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        let climb = dir.join("missing").join("..").join("x");
        assert_eq!(
            SystemPaths.canonicalize(climb.to_str().unwrap()).unwrap(),
            dir.join("x").to_string_lossy()
        );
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
                .canonicalize(through_link.to_str().unwrap())
                .unwrap(),
            dir.join("real").join("a.txt").to_string_lossy()
        );
    }

    /// A link to a file that does not exist yet resolves to its target:
    /// checking the link's own path would let a tool write into a protected
    /// folder through it (the hand-written resolver did, JAR-8).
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
                .canonicalize(dir.join("link").to_str().unwrap())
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

    /// The real resolver keeps the given case for a file to create
    /// (`.SSH/authorized_keys`, `.ssh` existing or not): the gate still asks
    /// for it, even in `off` mode, as Windows and macOS would write into
    /// `.ssh` (JAR-8, JAR-122); refused on the card, it does not run.
    #[tokio::test]
    async fn a_file_to_create_in_a_protected_folder_is_asked_whatever_the_case() {
        use std::collections::HashMap;

        use jarvis_core::{EventBus, PermissionGate, PlanFacts, PlanGate, Verdict};
        use jarvis_protocol::{
            Command, Event, Lang, PermissionReason, PermissionSettings, PluginId, ToolCall,
            ToolCallId, ToolPolicy, TurnId, UserDecision, ValidationMode,
        };

        let temp = tempfile::tempdir().unwrap();
        let dir = canonical(temp.path());
        let ssh = dir.join(".ssh");
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let gate = PermissionGate::new(
            bus,
            std::sync::Arc::new(SystemPaths),
            std::sync::Arc::new(NoStore),
            dir.join("data").to_str().unwrap(),
            PermissionSettings {
                revision: 0,
                validation: ValidationMode::Off,
                rules: Vec::new(),
                protected_folders: vec![ssh.to_string_lossy().into_owned()],
                forbidden_folders: Vec::new(),
            },
        )
        .unwrap();
        let plugin = PluginId::new("jarvis.files");
        gate.register(
            &plugin,
            &[ToolPolicy {
                name: "files.write".to_owned(),
                confirm: None,
                confirm_when: None,
                read_only: false,
                shallow: false,
                summary: None,
                paths: vec!["/path".to_owned()],
                always_allow_by: None,
                untrusted_output: false,
                label: None,
            }],
        );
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
                            settings_now: &HashMap::new(),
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
            assert!(
                matches!(&reviewed[0].verdict, Verdict::Refuse { .. }),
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

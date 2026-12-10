//! The free space of the disk a download goes to (JAR-253, ADR-0071): the
//! installer refuses a model that cannot fit before it fetches a byte,
//! rather than fail after gigabytes with a disk full.

use std::path::Path;
use std::sync::Arc;

use sysinfo::Disks;

/// Bytes kept free beyond what a model still needs: the records, the
/// partial folder's bookkeeping, and what the system and the other programs
/// write meanwhile. Proposed (JAR-253); a download that leaves the disk
/// with less than this is refused.
pub const RESERVE: u64 = 256 * 1024 * 1024;

/// Tells the bytes available to the user on the disk that holds a folder,
/// or `None` when it cannot tell. The system's by default
/// ([`system_free_space`]); tests give a fake one.
pub type FreeSpace = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// The bytes available to the user on the disk that holds `path`, as the
/// system reports them (`statvfs` on Unix, `GetDiskFreeSpaceEx` on
/// Windows, through `sysinfo`); `None` when no disk of the system holds it.
///
/// Blocking: it asks the system for its disks, so an async caller runs it on
/// a blocking thread (the installer does).
#[must_use]
pub fn system_free_space(path: &Path) -> Option<u64> {
    let path = resolved(path)?;
    let disks = Disks::new_with_refreshed_list();
    let holders = disks.list().iter().map(|disk| {
        (
            disk.mount_point().to_string_lossy().into_owned(),
            disk.available_space(),
        )
    });
    free_on(&path, cfg!(windows), holders)
}

/// `path` as the disks name it. On Unix the symbolic links are followed (a
/// data folder linked to another disk); on Windows the extended-length
/// prefix `canonicalize` adds is not one a disk's mount point has, so the
/// path is only made absolute.
fn resolved(path: &Path) -> Option<String> {
    let resolved = if cfg!(windows) {
        std::path::absolute(path).ok()?
    } else {
        path.canonicalize().ok()?
    };
    Some(resolved.to_string_lossy().into_owned())
}

/// The free bytes of the holder of `path` that has the longest mount point
/// (`/home` rather than `/` for `/home/me`), among `(mount point, free
/// bytes)`. A path is compared by its names: on Windows the case does not
/// count and both separators are one.
fn free_on(
    path: &str,
    windows: bool,
    holders: impl IntoIterator<Item = (String, u64)>,
) -> Option<u64> {
    let path = normal(path, windows);
    holders
        .into_iter()
        .filter_map(|(mount, free)| {
            let mount = normal(&mount, windows);
            let inside = path == mount || path.starts_with(&format!("{mount}/"));
            inside.then_some((mount.len(), free))
        })
        .max_by_key(|&(length, _)| length)
        .map(|(_, free)| free)
}

/// `path` with `/` as the only separator and no trailing one, and on
/// Windows without the `\\?\` prefix and in lower case.
fn normal(path: &str, windows: bool) -> String {
    let mut path = path.to_owned();
    if windows {
        path = path.replace('\\', "/").to_lowercase();
        if let Some(rest) = path.strip_prefix("//?/").map(str::to_owned) {
            path = rest;
        }
    }
    while path.len() > 1 && path.ends_with('/') {
        path.pop();
    }
    // The root `/` is the empty name, so `/x` is under it as `{mount}/` says.
    if path == "/" { String::new() } else { path }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holders(list: &[(&str, u64)]) -> Vec<(String, u64)> {
        list.iter()
            .map(|&(mount, free)| (mount.to_owned(), free))
            .collect()
    }

    #[test]
    fn the_longest_mount_point_that_holds_the_path_answers() {
        let disks = holders(&[("/", 1), ("/home", 2), ("/home/me/data", 3), ("/hom", 4)]);
        assert_eq!(free_on("/home/me/models", false, disks.clone()), Some(2));
        assert_eq!(
            free_on("/home/me/data/models", false, disks.clone()),
            Some(3)
        );
        assert_eq!(free_on("/home/me/data", false, disks.clone()), Some(3));
        // `/hom` is not a folder of `/home`: a name is compared whole.
        assert_eq!(free_on("/srv/models", false, disks), Some(1));
    }

    #[test]
    fn no_disk_holding_the_path_is_not_a_free_space() {
        assert_eq!(free_on("/x", false, holders(&[("/y", 5)])), None);
        assert_eq!(free_on("/x", false, holders(&[])), None);
    }

    #[test]
    fn a_windows_path_is_compared_without_its_case_prefix_or_separator_kind() {
        let disks = holders(&[("C:\\", 7), ("D:\\", 9), ("D:\\Games", 11)]);
        for path in [
            "C:\\Users\\Me\\AppData\\models",
            "c:/users/me/appdata/models",
            "\\\\?\\C:\\Users\\Me\\models",
        ] {
            assert_eq!(free_on(path, true, disks.clone()), Some(7), "{path}");
        }
        assert_eq!(free_on("d:\\games\\x", true, disks.clone()), Some(11));
        assert_eq!(free_on("D:\\Other", true, disks), Some(9));
    }

    #[test]
    fn the_system_reports_the_free_space_of_a_folder_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        // Skipped where the system lists no disk for it (a sandbox): the
        // installer then goes on without the check.
        if let Some(free) = system_free_space(dir.path()) {
            assert!(free > 0);
        }
    }
}

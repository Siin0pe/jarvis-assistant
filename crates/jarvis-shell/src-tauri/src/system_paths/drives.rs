//! The removable drives plugged in now (a USB key), read from the system
//! each time a path names one: a key comes and goes while Jarvis runs.

use std::path::PathBuf;

use sysinfo::Disks;

/// The mount points of the removable drives, sorted (`E:\`, `/media/me/KEY`);
/// none when the system does not list its drives.
pub(crate) fn removable() -> Vec<PathBuf> {
    let disks = match Disks::new_with_refreshed_list() {
        Ok(disks) => disks,
        Err(err) => {
            tracing::warn!(error = %err, "the drives were not read");
            return Vec::new();
        }
    };
    let mut drives: Vec<PathBuf> = disks
        .iter()
        .filter(|disk| disk.is_removable() && disk.total_space() > 0)
        .map(|disk| disk.mount_point().to_path_buf())
        .collect();
    drives.sort();
    drives.dedup();
    drives
}

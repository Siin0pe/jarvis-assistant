//! The removable drives plugged in now (a USB key), read from the system
//! each time a path names one: a key comes and goes while Jarvis runs.

use std::path::PathBuf;

use sysinfo::Disks;

/// The mount points of the removable drives, sorted (`E:\`, `/media/me/KEY`).
pub(crate) fn removable() -> Vec<PathBuf> {
    let mut drives: Vec<PathBuf> = Disks::new_with_refreshed_list()
        .list()
        .iter()
        .filter(|disk| disk.is_removable() && disk.total_space() > 0)
        .map(|disk| disk.mount_point().to_path_buf())
        .collect();
    drives.sort();
    drives.dedup();
    drives
}

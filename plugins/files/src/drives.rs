//! `files.drives`: every drive of the computer, as « Ce PC » shows them, so
//! the model finds a USB key, an external disk or a second disk by what it
//! sees rather than by a letter it guesses. Read from the system at each
//! call: a key comes and goes.

use bytesize::ByteSize;
use sysinfo::Disks;

/// One line per drive, sorted by its path: its path, its name, whether it is
/// removable, and its space.
pub(crate) fn listed() -> String {
    let disks = Disks::new_with_refreshed_list();
    let mut lines: Vec<String> = disks
        .list()
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| {
            let name = disk.name().to_string_lossy();
            let named = if name.trim().is_empty() {
                String::new()
            } else {
                format!(" « {} »", name.trim())
            };
            let kind = if disk.is_removable() {
                "removable (a USB key, a card)"
            } else {
                "fixed"
            };
            format!(
                "{}{named}: {kind}, {} free of {}",
                disk.mount_point().display(),
                gib(disk.available_space()),
                gib(disk.total_space()),
            )
        })
        .collect();
    lines.sort();
    lines.dedup();
    if lines.is_empty() {
        return "No drive was found.".to_owned();
    }
    lines.join("\n")
}

/// `bytes` in binary units, one decimal (« 12.3 GiB »).
fn gib(bytes: u64) -> String {
    ByteSize::b(bytes).display().iec().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drive_says_its_path_kind_and_space() {
        let text = listed();
        // The machine running the tests has at least its system drive.
        assert_ne!(text, "No drive was found.");
        for line in text.lines() {
            assert!(
                (line.contains(": fixed,") || line.contains(": removable (a USB key, a card),"))
                    && line.contains("iB free of ")
                    && line.ends_with("iB"),
                "{line}"
            );
        }
    }
}

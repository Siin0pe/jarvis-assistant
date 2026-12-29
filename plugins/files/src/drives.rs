//! `files.drives`: every drive of the computer, as « Ce PC » shows them, so
//! the model finds a USB key, an external disk or a second disk by what it
//! sees rather than by a letter it guesses. Read from the system at each
//! call: a key comes and goes.

use bytesize::ByteSize;
use sysinfo::Disks;

use crate::FilesError;

/// One line per drive, sorted by its path: its path, its name, whether it is
/// removable, and its space.
pub(crate) fn listed() -> Result<String, FilesError> {
    let mut lines: Vec<String> = Disks::new_with_refreshed_list()
        .map_err(|err| FilesError::Drives(err.into()))?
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
        return Ok("No drive was found.".to_owned());
    }
    Ok(lines.join("\n"))
}

/// `bytes` in binary units, one decimal (« 12.3 GiB »).
fn gib(bytes: u64) -> String {
    ByteSize::b(bytes).display().iec().to_string()
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn every_drive_says_its_path_kind_and_space() {
        let text = listed().expect("the drives are read");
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

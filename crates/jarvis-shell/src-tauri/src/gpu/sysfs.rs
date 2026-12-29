//! AMD's counters on Linux: the graphics card's memory and load,
//! read from `/sys/class/drm/card*/device/`.
//!
//! `mem_info_vram_used` and `mem_info_vram_total` hold bytes;
//! `gpu_busy_percent` holds the load, 0 to 100. A file the driver does not
//! give, or a value that is not a number, leaves that value `None`: the
//! reading never makes up a zero.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use jarvis_protocol::GpuSample;

/// The card's used video memory.
const VRAM_USED: &str = "mem_info_vram_used";
/// The card's video memory.
const VRAM_TOTAL: &str = "mem_info_vram_total";
/// The card's load, 0 to 100.
const BUSY_PERCENT: &str = "gpu_busy_percent";
/// Bytes in a MiB.
const BYTES_PER_MIB: u64 = 1024 * 1024;

/// The values of the card under `drm` with the most memory, the first of two
/// equal ones, or all `None`: a graphics chip in the processor counts as a
/// card here, with the little memory the machine sets aside for it.
pub(crate) fn sample(drm: &Path) -> GpuSample {
    cards(drm)
        .iter()
        .rev()
        .map(|folder| card(folder))
        .filter(|sample| *sample != GpuSample::default())
        .max_by_key(|sample| sample.vram_total_mib.map(jarvis_protocol::Mib::get))
        .unwrap_or_default()
}

/// The card folders under `drm`, ignoring connectors such as `card0-DP-1`.
fn cards(drm: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut cards: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| is_card(&entry.file_name()))
        .map(|entry| entry.path())
        .collect();
    cards.sort();
    cards
}

/// Whether `name` is `card` followed by a number.
fn is_card(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|name| name.strip_prefix("card"))
        .is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// One card's values, from its `device` folder.
fn card(path: &Path) -> GpuSample {
    let device = path.join("device");
    GpuSample {
        vram_used_mib: read_mib(&device.join(VRAM_USED)),
        vram_total_mib: read_mib(&device.join(VRAM_TOTAL)),
        gpu_percent: read_percent(&device.join(BUSY_PERCENT)),
        // The kernel gives a PCI id here, not the card's name.
        name: None,
    }
}

/// A byte count as MiB; a value too large for the protocol's `u32` stays
/// unknown.
fn read_mib(path: &Path) -> Option<jarvis_protocol::Mib> {
    u32::try_from(read_number(path)? / BYTES_PER_MIB)
        .ok()
        .map(jarvis_protocol::Mib::new)
}

/// A load, 0 to 100. A number past 100 is garbage from the driver, not a
/// load.
fn read_percent(path: &Path) -> Option<f32> {
    u8::try_from(read_number(path)?)
        .ok()
        .filter(|value| *value <= 100)
        .map(f32::from)
}

/// The whole file as one number, or `None` when it is missing or not one.
fn read_number(path: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    text.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test setup outside #[test] functions")]

    use std::fs;

    use super::{BUSY_PERCENT, GpuSample, Path, VRAM_TOTAL, VRAM_USED, sample};
    use tempfile::tempdir;

    /// Writes `name`'s content under `drm/card0/device/`.
    fn write(drm: &Path, name: &str, value: &str) {
        let device = drm.join("card0").join("device");
        fs::create_dir_all(&device).unwrap();
        fs::write(device.join(name), value).unwrap();
    }

    #[test]
    fn a_cards_files_are_read_in_mib_and_percent() {
        let drm = tempdir().unwrap();
        write(drm.path(), VRAM_USED, "2147483648\n");
        write(drm.path(), VRAM_TOTAL, "8589934592\n");
        write(drm.path(), BUSY_PERCENT, "37\n");
        assert_eq!(
            sample(drm.path()),
            GpuSample {
                vram_used_mib: Some(jarvis_protocol::Mib::new(2_048)),
                vram_total_mib: Some(jarvis_protocol::Mib::new(8_192)),
                gpu_percent: Some(37.0),
                name: None,
            }
        );
    }

    #[test]
    fn a_card_is_read_rather_than_the_processors_chip_listed_first() {
        let drm = tempdir().unwrap();
        for (card, total) in [("card0", "536870912"), ("card1", "17163091968")] {
            let device = drm.path().join(card).join("device");
            fs::create_dir_all(&device).unwrap();
            fs::write(device.join(VRAM_TOTAL), total).unwrap();
        }
        assert_eq!(
            sample(drm.path()).vram_total_mib,
            Some(jarvis_protocol::Mib::new(16_368))
        );
    }

    #[test]
    fn a_missing_file_leaves_its_value_unknown() {
        let drm = tempdir().unwrap();
        write(drm.path(), VRAM_USED, "1073741824\n");
        write(drm.path(), VRAM_TOTAL, "4294967296\n");
        assert_eq!(
            sample(drm.path()),
            GpuSample {
                vram_used_mib: Some(jarvis_protocol::Mib::new(1_024)),
                vram_total_mib: Some(jarvis_protocol::Mib::new(4_096)),
                gpu_percent: None,
                name: None,
            }
        );
    }

    #[test]
    fn a_garbage_value_leaves_its_value_unknown() {
        let drm = tempdir().unwrap();
        write(drm.path(), VRAM_USED, "not a number\n");
        write(drm.path(), VRAM_TOTAL, "4294967296\n");
        write(drm.path(), BUSY_PERCENT, "101\n");
        assert_eq!(
            sample(drm.path()),
            GpuSample {
                vram_used_mib: None,
                vram_total_mib: Some(jarvis_protocol::Mib::new(4_096)),
                gpu_percent: None,
                name: None,
            }
        );
    }

    #[test]
    fn a_card_that_gives_nothing_reads_no_value() {
        let drm = tempdir().unwrap();
        fs::create_dir_all(drm.path().join("card0").join("device")).unwrap();
        // A connector is not a card.
        fs::create_dir_all(drm.path().join("card0-DP-1")).unwrap();
        assert_eq!(sample(drm.path()), GpuSample::default());
    }
}

//! Linux's graphics card counters: AMD's, under `/sys/class/drm`.
//!
//! Another vendor's card, or a machine without one, gives `None`: the
//! reading of a driver that exposes no such counter is not built.

use std::path::PathBuf;

use jarvis_protocol::GpuSample;

use super::sysfs;
use crate::manager::RunningServer;

/// The kernel's counters.
#[derive(Debug)]
pub(super) struct Counters {
    /// `/sys/class/drm` on a machine, a temporary folder in a test.
    drm: PathBuf,
}

impl Default for Counters {
    fn default() -> Self {
        Self {
            drm: PathBuf::from("/sys/class/drm"),
        }
    }
}

impl Counters {
    /// The AMD card with the most memory: the kernel does not say which one
    /// the server is on. Blocks.
    pub(super) fn sample(&self, _running: Option<RunningServer>) -> GpuSample {
        sysfs::sample(&self.drm)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use jarvis_protocol::Mib;
    use tempfile::tempdir;

    use super::{Counters, GpuSample};

    #[test]
    fn the_counters_read_a_cards_values() {
        let drm = tempdir().unwrap();
        let device = drm.path().join("card0").join("device");
        fs::create_dir_all(&device).unwrap();
        fs::write(device.join("mem_info_vram_used"), "2147483648\n").unwrap();
        fs::write(device.join("mem_info_vram_total"), "8589934592\n").unwrap();
        fs::write(device.join("gpu_busy_percent"), "37\n").unwrap();
        let counters = Counters {
            drm: drm.path().to_path_buf(),
        };
        assert_eq!(
            counters.sample(None),
            GpuSample {
                vram_used_mib: Some(Mib::new(2_048)),
                vram_total_mib: Some(Mib::new(8_192)),
                gpu_percent: Some(37.0),
                name: None,
            }
        );
    }

    #[test]
    fn a_machine_without_a_card_gives_all_none() {
        let drm = tempdir().unwrap();
        let counters = Counters {
            drm: drm.path().to_path_buf(),
        };
        assert_eq!(counters.sample(None), GpuSample::default());
    }
}

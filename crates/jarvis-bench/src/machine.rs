//! The machine a measure ran on, as the report gives it.

use serde::{Deserialize, Serialize};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// What a measure depends on in the machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    /// Host name, to tell the machines of a report apart.
    pub host: String,
    /// Processor model.
    pub cpu: String,
    /// Logical cores.
    pub logical_cores: usize,
    /// Vector instructions that ONNX Runtime uses when present.
    pub cpu_features: Vec<String>,
    /// Total memory, in GiB.
    pub memory_gib: f64,
    /// Operating system and version.
    pub os: String,
    /// Kernel version.
    pub kernel: String,
    /// System load average over 1, 5 and 15 minutes when the measure
    /// started (always 0 on Windows, which has none).
    pub load_average: [f64; 3],
}

impl Machine {
    /// Reads the machine running the bench; what the system does not give is
    /// `unknown`, or 0.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "memory in bytes stays far below 2^52"
    )]
    pub fn current() -> Self {
        let system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )
        .ok();
        let cpus = system.as_ref().map_or_default(System::cpus);
        let cpu = cpus
            .first()
            .map_or_else(unknown, |cpu| cpu.brand().trim().to_owned());
        Self {
            host: System::host_name().unwrap_or_else(|_unread| unknown()),
            cpu,
            logical_cores: cpus.len(),
            cpu_features: cpu_features(),
            memory_gib: system.as_ref().map_or_default(System::total_memory) as f64
                / (1024.0 * 1024.0 * 1024.0),
            os: System::long_os_version().unwrap_or_else(|_unread| std::env::consts::OS.to_owned()),
            kernel: System::kernel_version().unwrap_or_else(|_unread| unknown()),
            load_average: System::load_average()
                .map_or_default(|load| [load.one, load.five, load.fifteen]),
        }
    }
}

/// What the report says when the system does not tell.
fn unknown() -> String {
    "unknown".to_owned()
}

/// The vector instructions of the processor that matter to inference.
fn cpu_features() -> Vec<String> {
    #[cfg(target_arch = "x86_64")]
    {
        let mut features = Vec::new();
        for (name, present) in [
            ("avx", std::arch::is_x86_feature_detected!("avx")),
            ("f16c", std::arch::is_x86_feature_detected!("f16c")),
            ("avx2", std::arch::is_x86_feature_detected!("avx2")),
            ("fma", std::arch::is_x86_feature_detected!("fma")),
            ("avx512f", std::arch::is_x86_feature_detected!("avx512f")),
        ] {
            if present {
                features.push(name.to_owned());
            }
        }
        features
    }
    #[cfg(target_arch = "aarch64")]
    {
        let mut features = vec!["neon".to_owned()];
        if std::arch::is_aarch64_feature_detected!("dotprod") {
            features.push("dotprod".to_owned());
        }
        features
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Machine;

    #[test]
    fn reads_the_machine() {
        let machine = Machine::current();
        assert!(machine.logical_cores >= 1);
        assert!(machine.memory_gib > 0.1);
        assert_ne!(machine.os, "");
        #[cfg(target_arch = "x86_64")]
        assert!(machine.cpu_features.iter().all(|f| !f.is_empty()));
    }
}

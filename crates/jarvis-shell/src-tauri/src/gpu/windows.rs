//! Windows selects one device actually offered by the shipped server.
//! DXGI supplies dedicated memory (Vulkan may count shared RAM), PDH
//! samples the matching adapter, and NVML remains available on NVIDIA.
mod counters;

use super::nvml::NvmlProbe;
use async_trait::async_trait;
use counters::{Adapter, Counters};
use jarvis_protocol::{GpuProbe, GpuSample, Mib, NvidiaCard};
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

pub(crate) fn configured(config: &jarvis_model::LlamaServerConfig) -> Arc<dyn GpuProbe> {
    Arc::new(Probe {
        program: config.binary.clone(),
        device: Arc::clone(&config.device),
        selected: OnceLock::new(),
        nvml: NvmlProbe::new(),
    })
}

struct Probe {
    program: PathBuf,
    device: Arc<OnceLock<String>>,
    selected: OnceLock<Arc<Selected>>,
    nvml: NvmlProbe,
}

struct Selected {
    card: NvidiaCard,
    luid: Option<String>,
    counters: Mutex<Option<Counters>>,
}

#[derive(Debug)]
struct Device {
    id: String,
    index: u32,
    name: String,
    total: u32,
    free: u32,
    luid: Option<String>,
}

fn parse(line: &str, adapters: &[Adapter]) -> Option<Device> {
    let (id, rest) = line.trim().split_once(": ")?;
    let index = id
        .strip_prefix("CUDA")
        .or_else(|| id.strip_prefix("Vulkan"))?
        .parse::<u32>()
        .ok()?;
    let (name, memory) = rest.rsplit_once(" (")?;
    let (capacity, free) = memory.strip_suffix(" MiB free)")?.split_once(" MiB, ")?;
    let capacity = capacity.parse::<u32>().ok()?;
    let free = free.parse::<u32>().ok()?;
    let adapter = adapters.iter().find(|a| a.name.eq_ignore_ascii_case(name));
    let total = adapter.map_or(capacity, |a| a.dedicated.min(capacity));
    Some(Device {
        id: id.into(),
        index,
        name: name.into(),
        total,
        free: free.min(total),
        luid: adapter.map(|a| a.luid.clone()),
    })
}

fn choose(output: &str, adapters: &[Adapter], preference: &str) -> Option<Device> {
    if preference.eq_ignore_ascii_case("cpu") || preference.eq_ignore_ascii_case("none") {
        return None;
    }
    output
        .lines()
        .filter_map(|line| parse(line, adapters))
        .max_by_key(|d| {
            let backend = if d.id.starts_with("CUDA") {
                "CUDA"
            } else {
                "Vulkan"
            };
            (
                d.id.eq_ignore_ascii_case(preference) || backend.eq_ignore_ascii_case(preference),
                d.total,
                backend == "CUDA",
                d.free,
                std::cmp::Reverse(d.index),
            )
        })
}

impl Probe {
    async fn detect(&self) -> Option<Device> {
        // Only probe the bundled runtime. Development launchers and test
        // doubles without a GPU backend retain their original arguments.
        let program = self.program.clone();
        let bundled = tokio::task::spawn_blocking(move || {
            program.with_file_name("ggml-vulkan.dll").is_file()
                || program.with_file_name("ggml-cuda.dll").is_file()
        })
        .await
        .ok()?;
        if !bundled {
            return None;
        }
        let preference = std::env::var("JARVIS_GPU").unwrap_or_default();
        let preference = preference.trim();
        if preference.eq_ignore_ascii_case("cpu") || preference.eq_ignore_ascii_case("none") {
            self.device.get_or_init(|| "none".to_owned());
            return None;
        }
        let mut command = tokio::process::Command::new(&self.program);
        command
            .arg("--list-devices")
            .creation_flags(0x0800_0000)
            .kill_on_drop(true);
        let output = tokio::time::timeout(
            jarvis_model::Timings::default().health_interval,
            command.output(),
        )
        .await
        .ok()?
        .ok()?;
        if !output.status.success() {
            return None;
        }
        let devices = String::from_utf8_lossy(&output.stdout);
        let adapters = tokio::task::spawn_blocking(counters::adapters).await.ok()?;
        let selected = choose(&devices, &adapters, preference);
        if selected.is_some() || devices.contains("(none)") {
            let id = selected.as_ref().map_or("none", |d| d.id.as_str());
            tracing::info!(device = id, "model device selected");
            self.device.get_or_init(|| id.to_owned());
        }
        selected
    }
}

#[async_trait]
impl GpuProbe for Probe {
    async fn sample(&self) -> GpuSample {
        let Some(selected) = self.selected.get().cloned() else {
            if self.device.get().is_some_and(|id| id == "none") {
                return GpuSample::default();
            }
            return self.nvml.sample().await.unwrap_or_default();
        };
        if self.device.get().is_some_and(|id| id == "CUDA0")
            && let Some(sample) = self.nvml.sample().await
        {
            return sample;
        }
        tokio::task::spawn_blocking(move || {
            let mut sample = GpuSample::default();
            if let Some(luid) = &selected.luid
                && let Some(counters) = selected.counters.lock().as_mut()
            {
                sample = counters.sample(luid);
            }
            sample.vram_total_mib = selected.card.vram_total_mib;
            sample
        })
        .await
        .unwrap_or_default()
    }

    async fn card(&self) -> Option<NvidiaCard> {
        if let Some(selected) = self.selected.get() {
            return Some(selected.card.clone());
        }
        let Some(device) = self.detect().await else {
            if self.device.get().is_some() {
                return None;
            }
            return self.nvml.card().await;
        };
        let driver_version = if device.id == "CUDA0" {
            self.nvml.card().await.and_then(|card| card.driver_version)
        } else {
            None
        };
        let backend = if device.id.starts_with("CUDA") {
            "CUDA"
        } else {
            "Vulkan"
        };
        let card = NvidiaCard {
            name: Some(format!("{} · {backend}", device.name)),
            vram_total_mib: Some(Mib::new(device.total)),
            vram_free_mib: Some(Mib::new(device.free)),
            driver_version,
        };
        let counters = tokio::task::spawn_blocking(Counters::open)
            .await
            .ok()
            .flatten();
        let selected = self.selected.get_or_init(|| {
            Arc::new(Selected {
                card,
                luid: device.luid,
                counters: Mutex::new(counters),
            })
        });
        Some(selected.card.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICES: &str = "Available devices:\n Vulkan0: AMD Radeon(TM) Graphics (20000 MiB, 19000 MiB free)\n Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)\n CUDA0: NVIDIA RTX (8192 MiB, 7000 MiB free)\n Vulkan2: NVIDIA RTX (8192 MiB, 8000 MiB free)";
    #[test]
    fn dedicated_memory_beats_shared_and_user_can_override() {
        let adapters = [Adapter {
            name: "AMD Radeon(TM) Graphics".into(),
            dedicated: 512,
            luid: "test".into(),
        }];
        for (preference, expected) in [("", "Vulkan1"), ("cuda", "CUDA0"), ("Vulkan0", "Vulkan0")] {
            assert_eq!(choose(DEVICES, &adapters, preference).unwrap().id, expected);
        }
        assert!(choose(DEVICES, &adapters, "cpu").is_none());
        assert!(choose("Available devices:\n (none)", &[], "").is_none());
        assert!(choose("CUDAx: Bad (64 MiB, 10 MiB free)", &[], "").is_none());
    }
    #[test]
    fn cuda_wins_a_duplicate_card() {
        assert_eq!(
            choose(
                &DEVICES
                    .replace("Vulkan0", "other")
                    .replace("Vulkan1", "other"),
                &[],
                ""
            )
            .unwrap()
            .id,
            "CUDA0"
        );
    }
}

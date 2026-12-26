//! The graphics cards llama-server can compute on, as `--list-devices`
//! prints them, and which one a launch takes (ADR-0125). Text in, values
//! out: the program is run by [`Launcher::list_devices`](crate::Launcher).

use std::cmp::Reverse;
use std::fmt;

use jarvis_protocol::{GpuBackend, GraphicsChoice, Mib};

/// What makes llama-server print its devices. `--verbose` comes first:
/// llama.cpp reads its arguments in order and lists the devices as soon as it
/// meets the second one, and only at that level does Vulkan say which device
/// shares the machine's memory (`uma: 1`, `ggml_vk_print_gpu_info` of
/// `ggml-vulkan.cpp` at b13551).
pub(crate) const LIST_ARGS: [&str; 2] = ["--verbose", "--list-devices"];

/// The most bytes read of each output of a listing. A listing holds a few
/// lines per device.
pub(crate) const LIST_BYTES: usize = 64 * 1024;

/// What a run of `llama-server --list-devices` wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceListing {
    /// Its standard output: the devices.
    pub stdout: String,
    /// Its error output: llama.cpp's log, with what each Vulkan device is.
    pub stderr: String,
}

/// The name llama-server gives a device: `CUDA0`, `Vulkan1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceId {
    /// What computes on it.
    pub backend: GpuBackend,
    /// Its number among that backend's devices.
    pub index: u32,
}

impl DeviceId {
    fn parse(name: &str) -> Option<Self> {
        let (backend, index) = if let Some(index) = name.strip_prefix("CUDA") {
            (GpuBackend::Cuda, index)
        } else {
            (GpuBackend::Vulkan, name.strip_prefix("Vulkan")?)
        };
        Some(Self {
            backend,
            index: index.parse().ok()?,
        })
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let backend = match self.backend {
            GpuBackend::Cuda => "CUDA",
            GpuBackend::Vulkan => "Vulkan",
        };
        write!(f, "{backend}{}", self.index)
    }
}

/// Whose memory a device counts as its own. Ordered, the best last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceMemory {
    /// The machine's: a graphics chip in the processor, or a driver that
    /// computes on the processor itself.
    Shared,
    /// llama-server's log does not say, or not in words Jarvis reads: the
    /// amount may be the machine's.
    Unknown,
    /// The card's own.
    Dedicated,
}

/// A graphics card llama-server can compute on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Its name for llama-server.
    pub id: DeviceId,
    /// The card's name, as its driver reports it.
    pub name: String,
    /// Its memory, the machine's unless [`memory`](Self::memory) says it is
    /// the card's own.
    pub total: Mib,
    /// What is free of it.
    pub free: Mib,
    /// Whose memory that is.
    pub memory: DeviceMemory,
}

/// What a launch computes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// A card, by its name for llama-server.
    Card(DeviceId),
    /// The processor alone.
    Processor,
}

impl fmt::Display for Placement {
    /// The value of `--device`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Card(id) => id.fmt(f),
            Self::Processor => f.write_str("none"),
        }
    }
}

/// The devices of one listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Devices(Vec<Device>);

impl Devices {
    /// Reads a listing. `None` when it is not one, or when it names only
    /// devices of a backend Jarvis does not ship (a development build of
    /// llama-server for `ROCm` or Metal): the server then keeps its own
    /// choice, never the processor for want of a known name.
    pub(crate) fn read(listing: &DeviceListing) -> Option<Self> {
        let (_, printed) = listing.stdout.split_once("Available devices:")?;
        let mut devices = Vec::new();
        let mut unknown = false;
        for line in printed.lines().map(str::trim) {
            if line.is_empty() || line == "(none)" {
                continue;
            }
            match device(line, &listing.stderr) {
                Some(device) => devices.push(device),
                None => unknown = true,
            }
        }
        if devices
            .iter()
            .any(|device| device.memory == DeviceMemory::Unknown)
        {
            tracing::warn!("llama-server does not say whose memory a device counts");
        }
        (!devices.is_empty() || !unknown).then_some(Self(devices))
    }

    /// The device llama-server names `id`.
    pub(crate) fn get(&self, id: DeviceId) -> Option<&Device> {
        self.0.iter().find(|device| device.id == id)
    }

    /// What `choice` runs the model on; `None` leaves it to llama-server.
    ///
    /// That is « Automatique » when no card is known to have its own memory
    /// and one device's is unknown: llama-server knows its devices' types and
    /// takes a card before a graphics chip (`llama_prepare_model_devices` of
    /// `llama.cpp` at b13551), where Jarvis could only compare amounts.
    pub(crate) fn place(&self, choice: GraphicsChoice) -> Option<Placement> {
        let wanted = match choice {
            GraphicsChoice::Processor => return Some(Placement::Processor),
            GraphicsChoice::Automatic => return self.automatic(),
            GraphicsChoice::Cuda => GpuBackend::Cuda,
            GraphicsChoice::Vulkan => GpuBackend::Vulkan,
        };
        self.0
            .iter()
            .filter(|device| device.id.backend == wanted)
            .max_by_key(|device| rank(device))
            .map_or_else(
                || self.automatic(),
                |device| Some(Placement::Card(device.id)),
            )
    }

    fn automatic(&self) -> Option<Placement> {
        if let Some(best) = self.best() {
            return Some(Placement::Card(best.id));
        }
        let unknown = self
            .0
            .iter()
            .any(|device| device.memory == DeviceMemory::Unknown);
        (!unknown).then_some(Placement::Processor)
    }

    /// The dedicated card [`GraphicsChoice::Automatic`] takes. A device that
    /// shares the machine's memory, or may, is never taken here: its memory
    /// says nothing of the model it can run.
    pub(crate) fn best(&self) -> Option<&Device> {
        self.0
            .iter()
            .filter(|device| device.memory == DeviceMemory::Dedicated)
            .max_by_key(|device| rank(device))
    }
}

/// The order of the cards, the best last: whose memory it is, then the most
/// memory, then CUDA, then the first listed. The memory is counted in whole
/// GiB, as the catalogue's tiers are: CUDA and Vulkan report the same NVIDIA
/// card a few MiB apart, which must not decide between them.
fn rank(device: &Device) -> (DeviceMemory, u32, bool, Reverse<u32>) {
    (
        device.memory,
        device.total.whole_gib().get(),
        device.id.backend == GpuBackend::Cuda,
        Reverse(device.id.index),
    )
}

/// One line of the listing: `Vulkan0: AMD Radeon RX 6800 XT (16368 MiB,
/// 15000 MiB free)` (`common_print_available_devices` of `common/arg.cpp`).
/// The name may hold parentheses and commas, so the memory is read from the
/// end.
fn device(line: &str, log: &str) -> Option<Device> {
    let (id, rest) = line.split_once(": ")?;
    let id = DeviceId::parse(id)?;
    let (name, memory) = rest.rsplit_once(" (")?;
    let (total, free) = memory.strip_suffix(" MiB free)")?.split_once(" MiB, ")?;
    Some(Device {
        id,
        name: name.to_owned(),
        total: Mib::new(total.parse().ok()?),
        free: Mib::new(free.parse().ok()?),
        memory: match id.backend {
            GpuBackend::Cuda => DeviceMemory::Dedicated,
            GpuBackend::Vulkan => vulkan_memory(log, id.index),
        },
    })
}

/// Whose memory Vulkan's device `index` counts, from llama.cpp's log:
/// `ggml_vulkan: 1 = AMD Radeon(TM) Graphics (AMD proprietary driver) | uma: 1
/// | …`, with the index of the listing. A driver that computes on the
/// processor (`llvmpipe`) is `uma: 0`, with a warning on the next line;
/// llama.cpp lists one only when `GGML_VK_VISIBLE_DEVICES` names it.
fn vulkan_memory(log: &str, index: u32) -> DeviceMemory {
    let start = format!("ggml_vulkan: {index} = ");
    let mut lines = log.lines();
    let Some((_, device)) = lines.by_ref().find_map(|line| line.split_once(&start)) else {
        return DeviceMemory::Unknown;
    };
    if lines
        .next()
        .is_some_and(|next| next.contains("Device type is CPU"))
    {
        return DeviceMemory::Shared;
    }
    match device
        .split(" | ")
        .find_map(|field| field.trim().strip_prefix("uma: "))
    {
        Some("0") => DeviceMemory::Dedicated,
        Some("1") => DeviceMemory::Shared,
        Some(_) | None => DeviceMemory::Unknown,
    }
}

#[cfg(test)]
mod tests;

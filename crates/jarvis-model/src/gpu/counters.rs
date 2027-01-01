//! Windows' own counters of a graphics card (« GPU Adapter Memory » and
//! « GPU Engine », what the Task Manager shows), read for the card a process
//! computes on, whatever its vendor.
//!
//! Windows names a card by the LUID it gives it at start, and each counter
//! by the process and the LUID: no name of a card is compared. This module
//! holds what the names say; [`wmi`](super::wmi) reads them.

use std::collections::HashMap;

use jarvis_protocol::Mib;

/// Bytes in a MiB.
const BYTES_PER_MIB: u64 = 1024 * 1024;

/// A counter of memory: its instance's name and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemoryCounter {
    pub(crate) name: String,
    pub(crate) dedicated: u64,
}

/// A counter of load: its instance's name and its percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EngineCounter {
    pub(crate) name: String,
    pub(crate) percent: u64,
}

/// What Windows says of a card now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct CardUse {
    /// Its own memory in use, by every process.
    pub(crate) used: Option<Mib>,
    /// The load of its busiest engine, 0 to 100, as the Task Manager counts
    /// it.
    pub(crate) percent: Option<f32>,
}

/// What `process` computes on and how busy that card is; `None` when it
/// holds no memory of any card.
///
/// `processes` serves only to find the card: Microsoft says the counters
/// per process can be wrong, so the memory in use is the adapter's.
pub(crate) fn card_use(
    process: u32,
    processes: &[MemoryCounter],
    adapters: &[MemoryCounter],
    engines: &[EngineCounter],
) -> Option<CardUse> {
    let luid = luid_of(process, processes)?;
    let used = adapters
        .iter()
        .find(|adapter| luid_in(&adapter.name) == Some(luid))
        .and_then(|adapter| u32::try_from(adapter.dedicated / BYTES_PER_MIB).ok())
        .map(Mib::new);
    Some(CardUse {
        used,
        percent: busiest(luid, engines),
    })
}

/// The card `process` holds the most memory of: a Vulkan program may open
/// every card to choose one.
fn luid_of(process: u32, processes: &[MemoryCounter]) -> Option<&str> {
    let start = format!("pid_{process}_");
    processes
        .iter()
        .filter(|counter| counter.dedicated > 0 && counter.name.starts_with(&start))
        .max_by_key(|counter| counter.dedicated)
        .and_then(|counter| luid_in(&counter.name))
}

/// The LUID in an instance's name, both halves:
/// `pid_4242_luid_0x00000000_0x0000D3C4_phys_0` gives
/// `0x00000000_0x0000D3C4`.
fn luid_in(name: &str) -> Option<&str> {
    let (_, rest) = name.split_once("luid_")?;
    let (luid, _) = rest.split_once("_phys_")?;
    Some(luid)
}

/// The busiest engine of the card: each engine's load is the sum of what
/// every process puts on it. `None` when Windows lists none.
fn busiest(luid: &str, engines: &[EngineCounter]) -> Option<f32> {
    let mut loads: HashMap<&str, u64> = HashMap::new();
    for engine in engines {
        if luid_in(&engine.name) != Some(luid) {
            continue;
        }
        // `…_phys_0_eng_3_engtype_Compute_0`: one engine, for one process.
        if let Some((_, id)) = engine.name.split_once("_phys_") {
            let load = loads.entry(id).or_default();
            *load = load.saturating_add(engine.percent);
        }
    }
    let busiest = loads.into_values().max()?.min(100);
    u8::try_from(busiest).ok().map(f32::from)
}

#[cfg(test)]
mod tests {
    use super::{CardUse, EngineCounter, MemoryCounter, Mib, busiest, card_use};

    const RADEON: &str = "luid_0x00000000_0x0000D3C4";
    const CHIP: &str = "luid_0x00000000_0x0000E1B2";
    const GIB: u64 = 1024 * 1024 * 1024;

    fn memory(name: &str, dedicated: u64) -> MemoryCounter {
        MemoryCounter {
            name: name.to_owned(),
            dedicated,
        }
    }

    fn engine(name: &str, percent: u64) -> EngineCounter {
        EngineCounter {
            name: name.to_owned(),
            percent,
        }
    }

    #[test]
    fn the_card_measured_is_the_one_the_server_computes_on() {
        // The chip in the processor is listed first and is busy with the
        // screen: neither its memory nor its load is the Radeon's.
        let processes = [
            memory(&format!("pid_42_{CHIP}_phys_0"), GIB / 1024),
            memory(&format!("pid_42_{RADEON}_phys_0"), 3 * GIB),
            memory(&format!("pid_7_{CHIP}_phys_0"), 5 * GIB),
        ];
        let adapters = [
            memory(&format!("{CHIP}_phys_0"), GIB / 2),
            memory(&format!("{RADEON}_phys_0"), 4 * GIB),
        ];
        let engines = [
            engine(&format!("pid_7_{CHIP}_phys_0_eng_0_engtype_3D"), 90),
            engine(&format!("pid_42_{RADEON}_phys_0_eng_1_engtype_Compute"), 61),
        ];
        assert_eq!(
            card_use(42, &processes, &adapters, &engines),
            Some(CardUse {
                used: Some(Mib::new(4_096)),
                percent: Some(61.0),
            })
        );
    }

    #[test]
    fn a_process_id_is_read_whole() {
        // 42 is not 4242.
        let processes = [memory(&format!("pid_4242_{RADEON}_phys_0"), GIB)];
        assert_eq!(card_use(42, &processes, &[], &[]), None);
    }

    #[test]
    fn a_process_without_memory_of_a_card_has_no_card() {
        let processes = [memory(&format!("pid_42_{RADEON}_phys_0"), 0)];
        assert_eq!(card_use(42, &processes, &[], &[]), None);
    }

    #[test]
    fn the_load_is_the_busiest_engines_summed_over_processes() {
        let name = |pid: u32, engine: &str| format!("pid_{pid}_{RADEON}_phys_0_{engine}");
        let engines = [
            engine(&name(42, "eng_0_engtype_3D"), 20),
            engine(&name(7, "eng_0_engtype_3D"), 25),
            engine(&name(42, "eng_1_engtype_Copy"), 40),
        ];
        let luid = "0x00000000_0x0000D3C4";
        assert_eq!(busiest(luid, &engines), Some(45.0));
        // Rounded counters may add up past a full engine.
        let full = [
            engine(&name(42, "eng_0_engtype_3D"), 70),
            engine(&name(7, "eng_0_engtype_3D"), 40),
        ];
        assert_eq!(busiest(luid, &full), Some(100.0));
        assert_eq!(busiest(luid, &[]), None);
    }
}

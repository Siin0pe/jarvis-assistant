//! What the machine says of itself: the date and time, the disks, the
//! processor, memory and battery, the programs running. Only reads.

use std::collections::BTreeMap;

use bytesize::ByteSize;
use sysinfo::{CpuRefreshKind, Disks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::battery;

/// Programs listed at most, proposed: the largest by memory, enough to name
/// what is open, short enough for a small model's context.
pub const PROGRAMS_MAX: usize = 30;

/// `bytes` in binary units, one decimal (« 1.5 GiB »).
fn gib(bytes: u64) -> String {
    ByteSize::b(bytes).display().iec().to_string()
}

/// The local date and time, the weekday and the time zone.
#[must_use]
pub fn time() -> String {
    jiff::ZonedDateTime::now()
        .strftime("%A %-d %B %Y, %H:%M (%Q)")
        .to_string()
}

/// Each disk: where it is mounted, its free and total space.
#[must_use]
pub fn disks() -> String {
    let disks = Disks::new_with_refreshed_list();
    let mut lines: Vec<String> = disks
        .list()
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| {
            let removable = if disk.is_removable() {
                ", removable"
            } else {
                ""
            };
            format!(
                "{}: {} free of {}{removable}",
                disk.mount_point().display(),
                gib(disk.available_space()),
                gib(disk.total_space()),
            )
        })
        .collect();
    lines.sort();
    lines.dedup();
    if lines.is_empty() {
        return "No disk was found.".to_owned();
    }
    lines.join("\n")
}

/// The system, the processor, the memory and the battery.
#[must_use]
pub fn machine() -> String {
    let mut system = System::new();
    system.refresh_cpu_list(CpuRefreshKind::nothing());
    system.refresh_memory();
    let unknown = || "unknown".to_owned();
    let processor = system
        .cpus()
        .first()
        .map_or_else(unknown, |cpu| cpu.brand().trim().to_owned());
    let mut lines = vec![
        format!(
            "System: {}",
            System::long_os_version().unwrap_or_else(unknown)
        ),
        format!(
            "Processor: {processor}, {} logical cores",
            system.cpus().len()
        ),
        format!(
            "Memory: {} used of {}, {} available",
            gib(system.used_memory()),
            gib(system.total_memory()),
            gib(system.available_memory()),
        ),
    ];
    lines.push(
        battery::read()
            .as_ref()
            .map_or_else(|| "Battery: none".to_owned(), ToString::to_string),
    );
    lines.join("\n")
}

/// The programs running, each name once with the memory of all its
/// processes, the largest first, at most [`PROGRAMS_MAX`].
#[must_use]
pub fn programs() -> String {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    let mut by_name: BTreeMap<String, u64> = BTreeMap::new();
    for process in system.processes().values() {
        let name = process.name().to_string_lossy().into_owned();
        *by_name.entry(name).or_default() += process.memory();
    }
    let mut ranked: Vec<(String, u64)> = by_name.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total = ranked.len();
    let mut lines: Vec<String> = ranked
        .into_iter()
        .take(PROGRAMS_MAX)
        .map(|(name, memory)| format!("{name}: {}", gib(memory)))
        .collect();
    if total > PROGRAMS_MAX {
        lines.push(format!("[{PROGRAMS_MAX} of {total} programs, the largest]"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_given_in_gigabytes_to_one_decimal() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(gib(0), "0 B");
        assert_eq!(gib(GIB * 3 / 2), "1.5 GiB");
        assert_eq!(gib(GIB * 512), "512.0 GiB");
    }

    #[test]
    fn the_machine_names_its_memory_and_the_programs_their_size() {
        assert!(machine().contains("Memory: "), "{}", machine());
        let listed = programs();
        assert!(listed.lines().count() <= PROGRAMS_MAX + 1, "{listed}");
        // Each size in a binary unit (« 312.4 MiB », « 1.2 GiB »).
        assert!(listed.contains("iB"), "{listed}");
    }

    #[test]
    fn the_time_names_the_weekday_and_the_time_zone() {
        let now = time();
        let weekdays = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        assert!(weekdays.iter().any(|day| now.starts_with(day)), "{now}");
        assert!(now.ends_with(')'), "{now}");
    }
}

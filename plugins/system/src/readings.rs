//! What the machine says of itself: the disks, the
//! processor, memory and battery, the programs running. Only reads.

use std::collections::BTreeMap;

use bytesize::ByteSize;
use jarvis_desktop::open_windows;
use sysinfo::{CpuRefreshKind, Disks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::error::SystemError;
use crate::taskbar::listed;

/// Programs listed at most, proposed: the largest by memory, enough to name
/// what is open, short enough for a small model's context.
pub const PROGRAMS_MAX: usize = 30;

/// What the model is told when `sysinfo` reads nothing.
fn unread(err: sysinfo::Error) -> SystemError {
    SystemError::Reading(err.into())
}

/// `bytes` in binary units, one decimal (« 1.5 GiB »).
fn gib(bytes: u64) -> String {
    ByteSize::b(bytes).display().iec().to_string()
}

/// Each disk: where it is mounted, its free and total space.
///
/// # Errors
///
/// [`SystemError::Reading`] when the system does not list its disks.
pub fn disks() -> Result<String, SystemError> {
    let mut lines: Vec<String> = Disks::new_with_refreshed_list()
        .map_err(unread)?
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
        return Ok("No disk was found.".to_owned());
    }
    Ok(lines.join("\n"))
}

/// The system, the processor, the memory and the battery.
///
/// # Errors
///
/// [`SystemError::Reading`] when the system gives none of its readings.
pub fn machine() -> Result<String, SystemError> {
    let mut system = System::new().map_err(unread)?;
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
            System::long_os_version().unwrap_or_else(|_unread| unknown())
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
        jarvis_desktop::read_battery()
            .as_ref()
            .map_or_else(|| "Battery: none".to_owned(), ToString::to_string),
    );
    Ok(lines.join("\n"))
}

/// The windows open, the front one first, then the programs running. The
/// windows tell what the user calls an open application; most programs have
/// none, and only the largest are named.
///
/// # Errors
///
/// [`SystemError::Reading`] when the system does not list its programs.
pub fn programs() -> Result<String, SystemError> {
    // Without Jarvis's own: the user talks to it, and asks about the others.
    let others = open_windows().map(|mut windows| {
        windows.retain(|window| !window.is_jarvis());
        windows
    });
    let windows = match others {
        Ok(windows) if windows.is_empty() => {
            "Open windows, Jarvis's own left out: none.".to_owned()
        }
        Ok(windows) => format!(
            "Open windows, Jarvis's own left out, the front one first:\n{}",
            listed(&windows)
        ),
        Err(error) => format!("Open windows: unknown ({error})."),
    };
    Ok(format!(
        "{windows}\n\nPrograms running, the largest in memory first:\n{}",
        running()?
    ))
}

/// The programs running, each name once with the memory of all its
/// processes, the largest first, at most [`PROGRAMS_MAX`].
fn running() -> Result<String, SystemError> {
    let mut system = System::new().map_err(unread)?;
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
    Ok(lines.join("\n"))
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
        let machine = machine().expect("the machine is read");
        assert!(machine.contains("Memory: "), "{machine}");
        let named = running().expect("the programs are read");
        assert!(named.lines().count() <= PROGRAMS_MAX + 1, "{named}");
        // Each size in a binary unit (« 312.4 MiB », « 1.2 GiB »).
        assert!(named.contains("iB"), "{named}");
    }

    #[test]
    fn the_open_windows_come_before_the_programs() {
        let told = programs().expect("the programs are read");
        let (windows, running) = told
            .split_once("\n\nPrograms running, ")
            .expect("both parts");
        assert!(windows.starts_with("Open windows"), "{told}");
        assert!(running.contains("iB"), "{told}");
    }
}

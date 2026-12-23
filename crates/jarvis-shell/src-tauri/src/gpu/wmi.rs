//! The counters of [`counters`](super::counters), asked of Windows through
//! WMI: a safe library, and names that do not change with the system's
//! language, as PDH's do (ADR-0125).

use serde::Deserialize;
use wmi::{WMIConnection, WMIError};

use super::counters::{CardUse, EngineCounter, MemoryCounter, card_use};

/// A line of `GPUProcessMemory` or `GPUAdapterMemory`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MemoryRow {
    name: String,
    dedicated_usage: u64,
}

/// A line of `GPUEngine`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EngineRow {
    name: String,
    utilization_percentage: u64,
}

/// What the card `process` computes on is used for now. Blocks: WMI answers
/// from another process, and has no limit of its own.
pub(crate) fn read(process: u32) -> Option<CardUse> {
    match query(process) {
        Ok(read) => read,
        Err(err) => {
            tracing::debug!(error = %err, "Windows' graphics counters did not answer");
            None
        }
    }
}

/// The three tables. The connection stays on this thread: COM ties it there,
/// and a new one costs little beside the queries.
fn query(process: u32) -> Result<Option<CardUse>, WMIError> {
    let wmi = WMIConnection::new()?;
    let processes = memory(&wmi, "GPUProcessMemory")?;
    let adapters = memory(&wmi, "GPUAdapterMemory")?;
    let engines: Vec<EngineRow> = wmi.raw_query(
        "SELECT Name, UtilizationPercentage \
         FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine",
    )?;
    let engines: Vec<EngineCounter> = engines
        .into_iter()
        .map(|row| EngineCounter {
            name: row.name,
            percent: row.utilization_percentage,
        })
        .collect();
    Ok(card_use(process, &processes, &adapters, &engines))
}

/// A table of memory: `table` is a constant of this file, never an input.
fn memory(wmi: &WMIConnection, table: &str) -> Result<Vec<MemoryCounter>, WMIError> {
    let rows: Vec<MemoryRow> = wmi.raw_query(format!(
        "SELECT Name, DedicatedUsage \
         FROM Win32_PerfFormattedData_GPUPerformanceCounters_{table}"
    ))?;
    Ok(rows
        .into_iter()
        .map(|row| MemoryCounter {
            name: row.name,
            dedicated: row.dedicated_usage,
        })
        .collect())
}

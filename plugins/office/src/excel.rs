//! What the Excel tools need from a workbook: a trait, its types, and the
//! system's implementation. The trait keeps tests away from `COM`.

mod address;
mod ports;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub(crate) use address::{check_cell, check_range};
// Only the tests name a cell or a shape outside the system module.
#[cfg(test)]
pub(crate) use ports::Cell;
pub(crate) use ports::{CellContent, CellValue, CellWrite, Excel, Sheet};

#[cfg(not(windows))]
pub(crate) use unsupported::SystemExcel;
#[cfg(windows)]
pub(crate) use windows::SystemExcel;

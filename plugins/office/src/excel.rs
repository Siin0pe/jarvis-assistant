//! What the Excel tools need from a workbook: a trait, its types, and the
//! system's implementation. The trait keeps tests away from `COM`.

mod address;
mod ports;

#[cfg(not(windows))]
mod unsupported;
#[cfg(windows)]
mod windows;

pub(crate) use address::{Area, Position, check_cell, check_range};
pub(crate) use ports::{Cell, CellContent, CellValue, CellWrite, Excel, Sheet};

#[cfg(not(windows))]
pub(crate) use unsupported::SystemExcel;
#[cfg(windows)]
pub(crate) use windows::SystemExcel;

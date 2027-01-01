//! The names of Google Sheets' tools that both the catalogue of Google's
//! servers and the confirmation card read (ADR-0238).

/// Reads a spreadsheet's title, which the card of a change names.
pub(crate) const GET_SPREADSHEET: &str = "get_spreadsheet";
/// Adds rows after a table.
pub(crate) const APPEND_VALUES: &str = "append_values";
/// Writes values in cells.
pub(crate) const UPDATE_VALUES: &str = "update_values";
/// Writes formulas in cells.
pub(crate) const UPDATE_FORMULAS: &str = "update_formulas";
/// Empties cells.
pub(crate) const BATCH_CLEAR_VALUES: &str = "batch_clear_values";

/// The tools that change a spreadsheet, each shown on its own card.
pub(crate) const CHANGES: &[&str] = &[
    APPEND_VALUES,
    UPDATE_VALUES,
    UPDATE_FORMULAS,
    BATCH_CLEAR_VALUES,
];

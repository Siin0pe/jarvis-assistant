//! Names as they are compared.

/// `name` as two names of an application are compared: the whole name, case
/// ignored.
pub(crate) fn folded(name: &str) -> String {
    name.trim().to_lowercase()
}

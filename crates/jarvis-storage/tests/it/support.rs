//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/config.rs"]
pub(crate) mod config;
#[path = "../support/history.rs"]
pub(crate) mod history;

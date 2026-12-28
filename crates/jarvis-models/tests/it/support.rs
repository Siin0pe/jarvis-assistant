//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/file_server.rs"]
pub(crate) mod file_server;
#[path = "../support/models.rs"]
pub(crate) mod models;
#[path = "../support/relocate.rs"]
pub(crate) mod relocate;

//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/fixtures.rs"]
pub(crate) mod fixtures;
#[path = "../support/session.rs"]
pub(crate) mod session;

//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/fake_llama.rs"]
pub(crate) mod fake_llama;
#[path = "../support/port.rs"]
pub(crate) mod port;
#[path = "../support/shell.rs"]
pub(crate) mod shell;

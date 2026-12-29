//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/audio.rs"]
pub(crate) mod audio;
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/service.rs"]
pub(crate) mod service;
#[path = "../support/silero.rs"]
pub(crate) mod silero;

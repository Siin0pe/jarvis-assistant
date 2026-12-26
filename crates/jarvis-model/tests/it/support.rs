//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[path = "../support/fake_http.rs"]
pub(crate) mod fake_http;
#[path = "../support/fake_server.rs"]
pub(crate) mod fake_server;
#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/logs.rs"]
pub(crate) mod logs;
#[path = "../support/setup.rs"]
pub(crate) mod setup;

//! The supports of the tests, each declared once: a test imports the one it
//! needs. Their files stay in `tests/support/`.

#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/asked.rs"]
pub(crate) mod asked;
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/attached.rs"]
pub(crate) mod attached;
#[expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/fakes.rs"]
pub(crate) mod fakes;
#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/logs.rs"]
pub(crate) mod logs;
#[expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/long_file.rs"]
pub(crate) mod long_file;
#[expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/mcp.rs"]
pub(crate) mod mcp;
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/orchestrator.rs"]
pub(crate) mod orchestrator;
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/permissions.rs"]
pub(crate) mod permissions;
#[expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/plugin_host.rs"]
pub(crate) mod plugin_host;
#[path = "../support/probes.rs"]
pub(crate) mod probes;
#[path = "../support/said.rs"]
pub(crate) mod said;
#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/sessions.rs"]
pub(crate) mod sessions;
#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#[path = "../support/settings_tool.rs"]
pub(crate) mod settings_tool;
#[path = "../support/time.rs"]
pub(crate) mod time;
#[path = "../support/update.rs"]
pub(crate) mod update;

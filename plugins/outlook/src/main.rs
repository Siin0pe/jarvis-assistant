//! `jarvis-outlook`, the Outlook plugin's MCP server on stdio.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_outlook::{Config, OutlookServer};
use jarvis_plugin_kit::serve_stdio;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    serve_stdio(
        env!("CARGO_BIN_NAME"),
        OutlookServer::new(&Config::default()),
    )
    .await
}

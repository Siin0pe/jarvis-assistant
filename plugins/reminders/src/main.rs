//! `jarvis-reminders`, the reminders plugin's MCP server on stdio.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_plugin_kit::{data_folder, serve_stdio};
use jarvis_reminders::RemindersServer;

/// Name of the plugin, which is also its folder under the data folder.
const PLUGIN: &str = "jarvis.reminders";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let server = data_folder(PLUGIN)
        .and_then(|folder| RemindersServer::open(folder).map_err(|error| error.to_string()));
    serve_stdio(env!("CARGO_BIN_NAME"), server).await
}

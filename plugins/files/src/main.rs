//! `jarvis-files`, the files plugin's MCP server on stdio.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_files::FilesServer;
use jarvis_plugin_kit::{data_folder, serve_stdio};

/// Name of the plugin, which is also its folder under the data folder.
const PLUGIN: &str = "jarvis.files";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let server = data_folder(PLUGIN).map(FilesServer::open);
    serve_stdio(env!("CARGO_BIN_NAME"), server).await
}

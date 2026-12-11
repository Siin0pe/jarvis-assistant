//! `jarvis-files`, the files plugin's MCP server on stdio (JAR-23).

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_files::FilesServer;
use rmcp::ServiceExt;

#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
fn fail(message: &str) -> ExitCode {
    eprintln!("jarvis-files: {message}");
    ExitCode::FAILURE
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let running = match FilesServer.serve(rmcp::transport::stdio()).await {
        Ok(running) => running,
        Err(error) => return fail(&format!("could not start: {error}")),
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("ended badly: {error}")),
    }
}

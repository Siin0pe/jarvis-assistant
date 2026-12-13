//! `jarvis-mail`, the mail plugin's MCP server on stdio.

#![forbid(unsafe_code)]
use std::path::PathBuf;
use std::process::ExitCode;

use jarvis_mail::{Account, MailServer};
use rmcp::ServiceExt;

/// Name of the plugin, which is also its folder under the data folder.
const PLUGIN: &str = "jarvis.mail";

/// The folder of the plugin's own data, `plugin-data/jarvis.mail/` of the data
/// folder: `JARVIS_DATA_DIR` when set, the same default the rest of Jarvis
/// uses otherwise (ADR-0012).
fn folder() -> Result<PathBuf, String> {
    let data = match std::env::var_os("JARVIS_DATA_DIR") {
        Some(folder) if !folder.is_empty() => PathBuf::from(folder),
        _ => dirs::data_local_dir()
            .map(|base| base.join("Jarvis"))
            .ok_or_else(|| "the system reports no local data folder".to_owned())?,
    };
    Ok(data.join("plugin-data").join(PLUGIN))
}

#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
fn fail(message: &str) -> ExitCode {
    eprintln!("jarvis-mail: {message}");
    ExitCode::FAILURE
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let folder = match folder() {
        Ok(folder) => folder,
        Err(reason) => return fail(&reason),
    };
    let account = Account::from_settings(|key| std::env::var(key).ok());
    let server = match MailServer::open(folder, account) {
        Ok(server) => server,
        Err(error) => return fail(&error.to_string()),
    };
    let running = match server.serve(rmcp::transport::stdio()).await {
        Ok(running) => running,
        Err(error) => return fail(&format!("could not start: {error}")),
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("ended badly: {error}")),
    }
}

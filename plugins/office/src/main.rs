//! `jarvis-office`, Jarvis's Office plugin (JAR-26): an `MCP` server on stdio
//! that reads and edits the Word documents the user has open, through `COM`,
//! with Track Changes forced on for every edit and restored afterwards
//! (spec §6.4.1, EF-18).
//!
//! Its tools are `office.list_open`, `docx.read` and `docx.edit` (replace,
//! insert or format). A document is named by the window name
//! `office.list_open` gives or by its full path, which the plugin
//! canonicalizes before matching. Arguments are parsed with
//! `deny_unknown_fields`, and every change is planned before Word is
//! touched. `COM` lives in `word::windows`, behind the `word::ports::Word`
//! trait; Linux and macOS answer « unavailable on this system ».
//!
//! `PowerPoint`, Excel, closed files (`OOXML` without Office) and the HUD surface
//! are follow-ups (JAR-27, JAR-28).

// What edits a document is called by the Windows implementation alone: the
// other systems answer « unavailable » before any of it.
#![cfg_attr(
    all(not(windows), not(test)),
    expect(dead_code, reason = "only the Windows implementation edits a document")
)]

mod args;
mod edit;
mod error;
mod format;
mod server;
mod word;

use std::process::ExitCode;

use rmcp::ServiceExt;
use server::OfficeServer;
use word::SystemWord;

/// Starts the `MCP` server on stdin and stdout, and waits for its end.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let running = match OfficeServer::new(SystemWord)
        .serve(rmcp::transport::stdio())
        .await
    {
        Ok(running) => running,
        Err(error) => {
            eprintln!("office could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("office ended badly: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PermissionReason, PluginManifest, PluginPermission};

    #[test]
    fn the_manifest_declares_the_office_tools_and_its_right() {
        let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
            .expect("the office manifest is valid");
        assert_eq!(manifest.plugin.id.as_str(), "jarvis.office");
        // The user turns it on: it drives Word and changes the document.
        assert!(!manifest.plugin.default_enabled);
        assert!(
            manifest
                .plugin
                .permissions
                .contains(&PluginPermission::Office)
        );
        let engine = manifest.engine.expect("an engine surface");
        let tool = |name: &str| {
            engine
                .tools
                .iter()
                .find(|tool| tool.name == name)
                .expect("the tool is declared")
        };
        assert!(tool("office.list_open").read_only);
        assert!(tool("docx.read").read_only);
        assert!(tool("docx.read").untrusted_output);
        assert!(!tool("docx.edit").read_only);
        assert_eq!(
            tool("docx.edit").confirm,
            Some(PermissionReason::EditDocument)
        );
    }
}

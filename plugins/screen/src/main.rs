//! `jarvis-screen`, Jarvis's screen plugin (JAR-25): an MCP server on stdio
//! that looks at a zone of the primary screen and returns the image to the
//! model's vision projector (EF-09).
//!
//! Its tool is `screen.look { x, y, width, height }`: the four arguments give
//! a zone in pixels from the primary screen's top-left corner; leaving all
//! four out captures the whole primary screen. The arguments are parsed with
//! `deny_unknown_fields`, the zone is checked against the captured screen
//! before it is cut, and the result is an MCP image content holding a PNG.
//!
//! Windows capture uses Windows Graphics Capture through `windows-capture`.
//! An interactive selector above the screen, and capture on Linux and macOS,
//! are follow-ups (JAR-25).

#![forbid(unsafe_code)]
mod capture;
mod frame;
mod look;
mod png;
mod server;
mod zone;

use std::process::ExitCode;

use capture::SystemCapturer;
use rmcp::ServiceExt;
use server::Screen;

/// Starts the MCP server on stdin and stdout, and waits for its end.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let running = match Screen::new(SystemCapturer)
        .serve(rmcp::transport::stdio())
        .await
    {
        Ok(running) => running,
        Err(err) => {
            eprintln!("screen could not start: {err}");
            return ExitCode::FAILURE;
        }
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("screen ended badly: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::PluginManifest;

    #[test]
    fn the_manifest_declares_the_look_tool() {
        let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
            .expect("the screen manifest is valid");
        assert_eq!(manifest.plugin.id.as_str(), "jarvis.screen");
        // The user turns it on: the model picks the zone, with no card.
        assert!(!manifest.plugin.default_enabled);
        let engine = manifest.engine.expect("an engine surface");
        let tool = engine
            .tools
            .iter()
            .find(|tool| tool.name == "screen.look")
            .expect("the look tool is declared");
        assert!(tool.read_only);
        assert!(tool.untrusted_output);
    }
}

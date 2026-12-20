//! `jarvis-screen`, Jarvis's screen plugin: an MCP server on stdio
//! that looks at the user's screens and returns their images to the model's
//! vision projector (EF-09).
//!
//! `screen.list` gives the screens, numbered left to right with their name,
//! size and place. `screen.look { screen, x, y, width, height }` captures one
//! screen (the active window's by default, or a number from the list) or
//! `"all"` of them; the four other arguments give a zone in pixels from the
//! chosen screen's top-left corner, and leaving them out captures the whole
//! screen. The arguments are parsed with `deny_unknown_fields`, the zone is
//! checked against the captured screen before it is cut, and each capture is
//! brought within its share of the look's visual tokens ([`shrink`]) before
//! it goes as an MCP image content holding a PNG.
//!
//! Windows lists the screens through `display-info` and captures through
//! Windows Graphics Capture (`windows-capture`). An interactive selector
//! above the screen, and capture on Linux and macOS, are follow-ups.

#![forbid(unsafe_code)]
mod capture;
#[cfg(test)]
mod fake;
mod frame;
mod look;
mod png;
mod screens;
mod server;
mod shrink;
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
    fn the_manifest_declares_the_list_and_look_tools() {
        let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
            .expect("the screen manifest is valid");
        assert_eq!(manifest.plugin.id.as_str(), "jarvis.screen");
        // The user turns it on: the model picks the zone, with no card.
        assert!(!manifest.plugin.default_enabled);
        let engine = manifest.engine.expect("an engine surface");
        let tool = |name: &str| {
            engine
                .tools
                .iter()
                .find(|tool| tool.name == name)
                .expect("the tool is declared")
        };
        let look = tool("screen.look");
        assert!(look.access.reads_only());
        assert!(look.untrusted_output);
        let list = tool("screen.list");
        assert!(list.access.reads_only());
    }
}

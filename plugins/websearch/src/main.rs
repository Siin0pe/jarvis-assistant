//! `jarvis-websearch`, the web search plugin's MCP server (JAR-24).
//!
//! It speaks MCP over stdio, as the plugin host starts it. The two tools are
//! described in [`jarvis_websearch`]. `--search-url` points the search at
//! another HTML endpoint; the tests use it for their local fake server, and
//! the application passes no argument.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_websearch::{Config, WebSearch, WebSearchServer};
use rmcp::ServiceExt;
use url::Url;

/// The address the search is posted to, when `--search-url` is given.
fn parse_args() -> Result<Option<Url>, String> {
    let mut arguments = std::env::args().skip(1);
    let mut endpoint = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--search-url" => {
                let value = arguments
                    .next()
                    .ok_or_else(|| "--search-url needs an address".to_owned())?;
                endpoint =
                    Some(Url::parse(&value).map_err(|error| format!("--search-url: {error}"))?);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(endpoint)
}

#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
fn fail(message: &str) -> ExitCode {
    eprintln!("jarvis-websearch: {message}");
    ExitCode::FAILURE
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let endpoint = match parse_args() {
        Ok(endpoint) => endpoint,
        Err(error) => return fail(&error),
    };
    let mut config = match Config::duckduckgo() {
        Ok(config) => config,
        Err(error) => return fail(&format!("the default configuration: {error}")),
    };
    if let Some(endpoint) = endpoint {
        config.search_endpoint = endpoint;
    }
    let engine = match WebSearch::new(config) {
        Ok(engine) => engine,
        Err(error) => return fail(&format!("the HTTP client: {error}")),
    };
    let running = match WebSearchServer::new(engine)
        .serve(rmcp::transport::stdio())
        .await
    {
        Ok(running) => running,
        Err(error) => return fail(&format!("could not start: {error}")),
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("ended badly: {error}")),
    }
}

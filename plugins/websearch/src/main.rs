//! `jarvis-websearch`, the web search plugin's MCP server.
//!
//! It speaks MCP over stdio, as the plugin host starts it. The three tools are
//! described in [`jarvis_websearch`]. `--search-url` points the search at
//! another HTML endpoint and `--fallback-url` its fallback at another
//! `MediaWiki` API; the tests use them for their local fake server, and the
//! application passes no argument.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_websearch::{Config, WebSearch, WebSearchServer};
use rmcp::ServiceExt;
use url::Url;

/// The addresses the command line gives in place of the application's.
#[derive(Debug, Default)]
struct Endpoints {
    /// `--search-url`: where the search is posted.
    search: Option<Url>,
    /// `--fallback-url`: the search API asked when the first engine fails.
    fallback: Option<Url>,
}

/// The value of `name`, the next argument, as an address.
fn address(name: &str, value: Option<String>) -> Result<Url, String> {
    let value = value.ok_or_else(|| format!("{name} needs an address"))?;
    Url::parse(&value).map_err(|error| format!("{name}: {error}"))
}

fn parse_args() -> Result<Endpoints, String> {
    let mut arguments = std::env::args().skip(1);
    let mut endpoints = Endpoints::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--search-url" => endpoints.search = Some(address(&argument, arguments.next())?),
            "--fallback-url" => endpoints.fallback = Some(address(&argument, arguments.next())?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(endpoints)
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
    let endpoints = match parse_args() {
        Ok(endpoints) => endpoints,
        Err(error) => return fail(&error),
    };
    let mut config = match Config::duckduckgo() {
        Ok(config) => config,
        Err(error) => return fail(&format!("the default configuration: {error}")),
    };
    if let Some(endpoint) = endpoints.search {
        config.search_endpoint = endpoint;
    }
    if let Some(endpoint) = endpoints.fallback {
        config.set_fallback_endpoint(endpoint);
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

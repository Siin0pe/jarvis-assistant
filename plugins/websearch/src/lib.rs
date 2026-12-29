//! `jarvis-websearch`, the web search plugin of Jarvis: searches
//! `DuckDuckGo`, with Wikipedia as its fallback, and reads a page, with no
//! server to host and no API key.
//!
//! Its MCP server is started by the plugin host as a child process
//! ([ADR-0004](../../../docs/decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).
//! The three tools are `websearch.search`, `websearch.read` and
//! `websearch.query_api`; a page read is returned as an MCP `resource_link`
//! besides the text the model reads, so the HUD can show it as a source. Their
//! output comes from outside and the manifest says so (`untrustedOutput`,
//! [ADR-0030]).
//!
//! Every request has the 30 s a tool gets (spec §6.2); a page is read up to
//! [`MAX_PAGE_BYTES`] and its cleaned text up to [`MAX_TEXT_BYTES`]. Searches
//! to `DuckDuckGo` are spaced, a refused one is tried again, then asked of
//! Wikipedia; a search neither engine answers gives the reason and a link to
//! open the results in the browser instead of nothing.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> Result<(), jarvis_websearch::Error> {
//! let engine = jarvis_websearch::WebSearch::new(jarvis_websearch::Config::duckduckgo()?)?;
//! let report = engine
//!     .search("délais de connexion", jarvis_protocol::Lang::Fr)
//!     .await?;
//! println!("{} results", report.hits.len());
//! # Ok(())
//! # }
//! ```
//!
//! [ADR-0030]: ../../../docs/decisions/ADR-0030-untrusted-sources-on-the-card.md

#![forbid(unsafe_code)]
mod api;
mod body;
mod client;
mod config;
mod duckduckgo;
mod error;
mod guard;
mod pace;
mod page;
mod report;
mod search;
mod tools;
mod wikipedia;
mod words;

pub use api::{ApiAnswer, MAX_ANSWER_BYTES};
pub use client::WebSearch;
pub use config::{Config, MAX_PAGE_BYTES, MAX_QUERY_CHARS, MAX_TEXT_BYTES, browser_search_url};
pub use error::{Error, SearchFailure};
pub use page::Page;
pub use report::{SearchEngine, SearchHit, SearchReport};
pub use tools::{QUERY_API_TOOL, READ_TOOL, SEARCH_TOOL, WebSearchServer};

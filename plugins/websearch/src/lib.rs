//! `jarvis-websearch`, the web search plugin of Jarvis (JAR-24): searches
//! `DuckDuckGo` and reads a page, with no server to host and no API key.
//!
//! Its MCP server is started by the plugin host as a child process
//! ([ADR-0004](../../../docs/decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)).
//! The two tools are `websearch.search` and `websearch.read`; a page read is
//! returned as an MCP `resource_link` besides the text the model reads, so
//! the HUD can show it as a source (JAR-170). Their output comes from outside
//! and the manifest says so (`untrustedOutput`, [ADR-0030]).
//!
//! Every request has the 30 s a tool gets (spec §6.2); a page is read up to
//! [`MAX_PAGE_BYTES`] and its cleaned text up to [`MAX_TEXT_BYTES`]. A search
//! the engine refuses gives a text and a link to open the results in the
//! browser instead of nothing.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> Result<(), jarvis_websearch::Error> {
//! let engine = jarvis_websearch::WebSearch::new(jarvis_websearch::Config::duckduckgo()?)?;
//! let report = engine.search("délais de connexion").await?;
//! println!("{} results", report.hits.len());
//! # Ok(())
//! # }
//! ```
//!
//! [ADR-0030]: ../../../docs/decisions/ADR-0030-untrusted-sources-on-the-card.md

#![forbid(unsafe_code)]
mod client;
mod config;
mod error;
mod guard;
mod page;
mod search;
mod tools;

pub use client::WebSearch;
pub use config::{Config, MAX_PAGE_BYTES, MAX_QUERY_CHARS, MAX_TEXT_BYTES, browser_search_url};
pub use error::Error;
pub use page::Page;
pub use search::{SearchHit, SearchReport};
pub use tools::{READ_TOOL, SEARCH_TOOL, WebSearchServer};

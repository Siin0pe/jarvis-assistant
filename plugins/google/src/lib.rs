//! `jarvis.google`: Jarvis's Google plugin (ADR-0238). Its MCP server offers
//! Google's Gmail, Calendar, Drive, Docs, Sheets and Slides tools, each
//! calling Google's MCP server with the short token the core lends in
//! `_meta["jarvis/accounts"]`. No long token, OAuth client or credential
//! store lives here.

#![forbid(unsafe_code)]
mod accounts;
mod agenda;
mod approval;
mod cards;
mod docs;
mod fetch;
mod mailbox;
mod names;
mod object_lookup;
mod offered;
mod servers;
mod slides;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod tests;
mod texts;
mod translated;

mod server;

pub use server::{Config, GoogleServer};

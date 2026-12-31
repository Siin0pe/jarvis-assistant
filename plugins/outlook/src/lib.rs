//! `jarvis.outlook`: Jarvis's Outlook plugin (ADR-0189). Its MCP server offers
//! the mailbox's and the calendar's tools, each calling Microsoft Graph with
//! the short token the core lends in `_meta["jarvis/accounts"]`. No long
//! token, OAuth client or credential store lives here.

#![forbid(unsafe_code)]
mod accounts;
mod aliases;
mod calendar;
mod graph;
mod names;
mod server;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod tests;
mod tools;

pub use server::{Config, OutlookServer};

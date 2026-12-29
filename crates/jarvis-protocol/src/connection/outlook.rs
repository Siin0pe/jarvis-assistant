//! Outlook, reached over Microsoft Graph without an MCP server (ADR-0189):
//! its address in the catalogue and the names of its tools.

/// The address its entry of the catalogue records in `config.toml`: what
/// tells an Outlook connection from an MCP server.
pub const MAILBOX_URL: &str = "https://graph.microsoft.com/v1.0/me/messages";

/// Finds mails.
pub const SEARCH_MESSAGES: &str = "outlook_search_messages";
/// Reads one mail.
pub const GET_MESSAGE: &str = "outlook_get_message";
/// Writes a draft.
pub const CREATE_DRAFT: &str = "outlook_create_draft";
/// Sends a mail, after its card (ADR-0122).
pub const SEND_MESSAGE: &str = "outlook_send_message";

/// The tools the model gets.
pub const OFFERED: &[&str] = &[SEARCH_MESSAGES, GET_MESSAGE, CREATE_DRAFT, SEND_MESSAGE];

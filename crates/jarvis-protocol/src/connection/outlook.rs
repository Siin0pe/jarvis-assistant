//! Outlook, reached over Microsoft Graph without an MCP server (ADR-0189):
//! its addresses in the catalogue and the names of its tools.

/// The address its mailbox entry of the catalogue records in `config.toml`:
/// what tells an Outlook mailbox connection from an MCP server.
pub const MAILBOX_URL: &str = "https://graph.microsoft.com/v1.0/me/messages";
/// The address its calendar entry of the catalogue records in `config.toml`:
/// what tells an Outlook calendar connection from an MCP server.
pub const CALENDAR_URL: &str = "https://graph.microsoft.com/v1.0/me/events";

/// Finds mails.
pub const SEARCH_MESSAGES: &str = "outlook_search_messages";
/// Reads one mail.
pub const GET_MESSAGE: &str = "outlook_get_message";
/// Writes a draft.
pub const CREATE_DRAFT: &str = "outlook_create_draft";
/// Sends a mail, after its card (ADR-0122).
pub const SEND_MESSAGE: &str = "outlook_send_message";

/// The mailbox tools the model gets.
pub const OFFERED: &[&str] = &[SEARCH_MESSAGES, GET_MESSAGE, CREATE_DRAFT, SEND_MESSAGE];

/// Lists calendar events in a time range.
pub const LIST_EVENTS: &str = "outlook_list_events";
/// Reads one calendar event.
pub const GET_EVENT: &str = "outlook_get_event";
/// Creates a calendar event.
pub const CREATE_EVENT: &str = "outlook_create_event";
/// Changes an existing calendar event.
pub const UPDATE_EVENT: &str = "outlook_update_event";

/// The calendar tools the model gets, none deleting an event.
pub const CALENDAR_OFFERED: &[&str] = &[LIST_EVENTS, GET_EVENT, CREATE_EVENT, UPDATE_EVENT];

//! The names of Google Agenda's tools that both the catalogue of Google's
//! servers and the words of a call read (ADR-0239).

/// Reads one event.
pub(crate) const GET_EVENT: &str = "get_event";
/// Lists the calendars.
pub(crate) const LIST_CALENDARS: &str = "list_calendars";
/// Lists events.
pub(crate) const LIST_EVENTS: &str = "list_events";
/// Finds events by their words.
pub(crate) const SEARCH_EVENTS: &str = "search_events";
/// Suggests a time free for everyone.
pub(crate) const SUGGEST_TIME: &str = "suggest_time";
/// Creates an event.
pub(crate) const CREATE_EVENT: &str = "create_event";
/// Changes an event.
pub(crate) const UPDATE_EVENT: &str = "update_event";
/// Answers an invitation.
pub(crate) const RESPOND_TO_EVENT: &str = "respond_to_event";

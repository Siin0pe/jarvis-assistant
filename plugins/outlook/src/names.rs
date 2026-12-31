//! The tools' names and the accounts they act for, each written once in the
//! enum.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The mailbox account declared in the manifest.
pub(crate) const MAILBOX_ACCOUNT: &str = "outlook";
/// The calendar account declared in the manifest.
pub(crate) const CALENDAR_ACCOUNT: &str = "outlook_calendar";
/// The mailbox of a work or school account.
pub(crate) const WORK_MAILBOX_ACCOUNT: &str = "outlook_work";
/// The calendar of a work or school account.
pub(crate) const WORK_CALENDAR_ACCOUNT: &str = "outlook_work_calendar";

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum OutlookTool {
    #[serde(rename = "outlook_search_messages")]
    SearchMessages,
    #[serde(rename = "outlook_get_message")]
    GetMessage,
    #[serde(rename = "outlook_create_draft")]
    CreateDraft,
    #[serde(rename = "outlook_send_message")]
    SendMessage,
    #[serde(rename = "outlook_list_events")]
    ListEvents,
    #[serde(rename = "outlook_get_event")]
    GetEvent,
    #[serde(rename = "outlook_create_event")]
    CreateEvent,
    #[serde(rename = "outlook_update_event")]
    UpdateEvent,
}

impl OutlookTool {
    /// The accounts whose short token this tool may use: the personal one,
    /// then the work or school one.
    pub(crate) const fn accounts(self) -> [&'static str; 2] {
        match self {
            Self::SearchMessages | Self::GetMessage | Self::CreateDraft | Self::SendMessage => {
                [MAILBOX_ACCOUNT, WORK_MAILBOX_ACCOUNT]
            }
            Self::ListEvents | Self::GetEvent | Self::CreateEvent | Self::UpdateEvent => {
                [CALENDAR_ACCOUNT, WORK_CALENDAR_ACCOUNT]
            }
        }
    }

    /// Whether the tool reads the mailbox rather than the calendar.
    pub(crate) const fn is_mailbox(self) -> bool {
        matches!(
            self,
            Self::SearchMessages | Self::GetMessage | Self::CreateDraft | Self::SendMessage
        )
    }
}

pub(crate) const SEARCH_MESSAGES: &str = OutlookTool::SearchMessages.name();
pub(crate) const GET_MESSAGE: &str = OutlookTool::GetMessage.name();
pub(crate) const CREATE_DRAFT: &str = OutlookTool::CreateDraft.name();
pub(crate) const SEND_MESSAGE: &str = OutlookTool::SendMessage.name();
pub(crate) const LIST_EVENTS: &str = OutlookTool::ListEvents.name();
pub(crate) const GET_EVENT: &str = OutlookTool::GetEvent.name();
pub(crate) const CREATE_EVENT: &str = OutlookTool::CreateEvent.name();
pub(crate) const UPDATE_EVENT: &str = OutlookTool::UpdateEvent.name();

#[cfg(test)]
pub(crate) const OFFERED: &[&str] = &[SEARCH_MESSAGES, GET_MESSAGE, CREATE_DRAFT, SEND_MESSAGE];
#[cfg(test)]
pub(crate) const CALENDAR_OFFERED: &[&str] = &[LIST_EVENTS, GET_EVENT, CREATE_EVENT, UPDATE_EVENT];

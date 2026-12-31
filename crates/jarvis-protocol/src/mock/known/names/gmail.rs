//! The names of Gmail's tools, read by the catalogue of Google's servers and
//! by a call's words, its reason to ask and its card (ADR-0122).

/// Reads a draft.
pub(crate) const GET_DRAFT: &str = "get_draft";
/// Reads one mail.
pub(crate) const GET_MESSAGE: &str = "get_message";
/// Reads a conversation.
pub(crate) const GET_THREAD: &str = "get_thread";
/// Lists the drafts.
pub(crate) const LIST_DRAFTS: &str = "list_drafts";
/// Lists the filters.
pub(crate) const LIST_FILTERS: &str = "list_filters";
/// Lists the labels.
pub(crate) const LIST_LABELS: &str = "list_labels";
/// Finds conversations.
pub(crate) const SEARCH_THREADS: &str = "search_threads";
/// Writes a draft.
pub(crate) const CREATE_DRAFT: &str = "create_draft";
/// Changes a draft.
pub(crate) const UPDATE_DRAFT: &str = "update_draft";
/// Sends a mail.
pub(crate) const SEND_MESSAGE: &str = "send_message";
/// Forwards a mail.
pub(crate) const FORWARD: &str = "forward";
/// Creates a label.
pub(crate) const CREATE_LABEL: &str = "create_label";
/// Changes a label.
pub(crate) const UPDATE_LABEL: &str = "update_label";
/// Creates a filter.
pub(crate) const CREATE_FILTER: &str = "create_filter";
/// Changes the labels of a mail.
pub(crate) const UPDATE_MESSAGE_LABELS: &str = "update_message_labels";
/// Labels a mail.
pub(crate) const LABEL_MESSAGE: &str = "label_message";
/// Labels a conversation.
pub(crate) const LABEL_THREAD: &str = "label_thread";
/// Takes a label off a mail.
pub(crate) const UNLABEL_MESSAGE: &str = "unlabel_message";
/// Takes a label off a conversation.
pub(crate) const UNLABEL_THREAD: &str = "unlabel_thread";
/// Marks a mail as spam.
pub(crate) const MARK_MESSAGE_SPAM: &str = "mark_message_spam";
/// Marks a conversation as spam.
pub(crate) const MARK_THREAD_SPAM: &str = "mark_thread_spam";
/// Takes a mail out of spam.
pub(crate) const UNMARK_MESSAGE_SPAM: &str = "unmark_message_spam";
/// Takes a conversation out of spam.
pub(crate) const UNMARK_THREAD_SPAM: &str = "unmark_thread_spam";
/// Puts a mail in the trash.
pub(crate) const TRASH_MESSAGE: &str = "trash_message";
/// Puts a conversation in the trash.
pub(crate) const TRASH_THREAD: &str = "trash_thread";
/// Takes a mail out of the trash.
pub(crate) const UNTRASH_MESSAGE: &str = "untrash_message";
/// Takes a conversation out of the trash.
pub(crate) const UNTRASH_THREAD: &str = "untrash_thread";

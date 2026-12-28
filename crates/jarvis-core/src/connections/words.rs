//! What a connection's tool says of itself to the user (ADR-0132). The tools
//! of the catalogue's servers are known by their names, which
//! <https://developers.google.com/workspace/guides/mcp-server-tools> lists:
//! each change has its words, and a lookup has none. Of any other server
//! Jarvis knows nothing: each of its tools has a receipt, whatever its name
//! says, since one too many is better than a change that shows nothing.
//! None of it reaches a permission (`policy.rs`).

use jarvis_protocol::connection::{docs, sheets, slides};
use jarvis_protocol::{CatalogueId, Lang, Localized, ToolLabel, ToolSpec};

use crate::messages;

/// A tool that changes something, and its words in the reader's language.
struct Change {
    tool: &'static str,
    /// The step, before it runs and when it did not succeed.
    step: fn(Lang) -> String,
    /// What was done.
    done: fn(Lang) -> String,
}

/// Google Agenda's lookups.
const AGENDA_LOOKUPS: [&str; 5] = [
    "get_event",
    "list_calendars",
    "list_events",
    "search_events",
    "suggest_time",
];

/// Google Agenda's changes.
const AGENDA: [Change; 4] = [
    Change {
        tool: "create_event",
        step: messages::calendar_create_event_step,
        done: messages::calendar_create_event_done,
    },
    Change {
        tool: "update_event",
        step: messages::calendar_update_event_step,
        done: messages::calendar_update_event_done,
    },
    Change {
        tool: "delete_event",
        step: messages::calendar_delete_event_step,
        done: messages::calendar_delete_event_done,
    },
    Change {
        tool: "respond_to_event",
        step: messages::calendar_respond_to_event_step,
        done: messages::calendar_respond_to_event_done,
    },
];

/// Gmail's lookups.
const GMAIL_LOOKUPS: [&str; 7] = [
    "get_draft",
    "get_message",
    "get_thread",
    "list_drafts",
    "list_filters",
    "list_labels",
    "search_threads",
];

/// Gmail's changes.
const GMAIL: [Change; 21] = [
    Change {
        tool: "create_draft",
        step: messages::gmail_create_draft_step,
        done: messages::gmail_create_draft_done,
    },
    Change {
        tool: "update_draft",
        step: messages::gmail_update_draft_step,
        done: messages::gmail_update_draft_done,
    },
    Change {
        tool: "send_message",
        step: messages::gmail_send_message_step,
        done: messages::gmail_send_message_done,
    },
    Change {
        tool: "reply",
        step: messages::gmail_reply_step,
        done: messages::gmail_reply_done,
    },
    Change {
        tool: "forward",
        step: messages::gmail_forward_step,
        done: messages::gmail_forward_done,
    },
    Change {
        tool: "create_label",
        step: messages::gmail_create_label_step,
        done: messages::gmail_create_label_done,
    },
    Change {
        tool: "update_label",
        step: messages::gmail_update_label_step,
        done: messages::gmail_update_label_done,
    },
    Change {
        tool: "create_filter",
        step: messages::gmail_create_filter_step,
        done: messages::gmail_create_filter_done,
    },
    Change {
        tool: "update_message_labels",
        step: messages::gmail_update_message_labels_step,
        done: messages::gmail_update_message_labels_done,
    },
    Change {
        tool: "label_message",
        step: messages::gmail_label_message_step,
        done: messages::gmail_label_message_done,
    },
    Change {
        tool: "label_thread",
        step: messages::gmail_label_thread_step,
        done: messages::gmail_label_thread_done,
    },
    Change {
        tool: "unlabel_message",
        step: messages::gmail_unlabel_message_step,
        done: messages::gmail_unlabel_message_done,
    },
    Change {
        tool: "unlabel_thread",
        step: messages::gmail_unlabel_thread_step,
        done: messages::gmail_unlabel_thread_done,
    },
    Change {
        tool: "mark_message_spam",
        step: messages::gmail_mark_message_spam_step,
        done: messages::gmail_mark_message_spam_done,
    },
    Change {
        tool: "mark_thread_spam",
        step: messages::gmail_mark_thread_spam_step,
        done: messages::gmail_mark_thread_spam_done,
    },
    Change {
        tool: "unmark_message_spam",
        step: messages::gmail_unmark_message_spam_step,
        done: messages::gmail_unmark_message_spam_done,
    },
    Change {
        tool: "unmark_thread_spam",
        step: messages::gmail_unmark_thread_spam_step,
        done: messages::gmail_unmark_thread_spam_done,
    },
    Change {
        tool: "trash_message",
        step: messages::gmail_trash_message_step,
        done: messages::gmail_trash_message_done,
    },
    Change {
        tool: "trash_thread",
        step: messages::gmail_trash_thread_step,
        done: messages::gmail_trash_thread_done,
    },
    Change {
        tool: "untrash_message",
        step: messages::gmail_untrash_message_step,
        done: messages::gmail_untrash_message_done,
    },
    Change {
        tool: "untrash_thread",
        step: messages::gmail_untrash_thread_step,
        done: messages::gmail_untrash_thread_done,
    },
];

/// Google Drive's lookups.
const DRIVE_LOOKUPS: [&str; 4] = [
    "get_file_metadata",
    "list_recent_files",
    "read_file_content",
    "search_files",
];

/// Google Drive's changes, those Jarvis offers (ADR-0145).
const DRIVE: [Change; 5] = [
    Change {
        tool: "create_file",
        step: messages::drive_create_file_step,
        done: messages::drive_create_file_done,
    },
    Change {
        tool: "copy_file",
        step: messages::drive_copy_file_step,
        done: messages::drive_copy_file_done,
    },
    Change {
        tool: "update_file",
        step: messages::drive_update_file_step,
        done: messages::drive_update_file_done,
    },
    Change {
        tool: "share_file",
        step: messages::drive_share_file_step,
        done: messages::drive_share_file_done,
    },
    Change {
        tool: "trash_file",
        step: messages::drive_trash_file_step,
        done: messages::drive_trash_file_done,
    },
];

/// Google Sheets' lookups.
const SHEETS_LOOKUPS: [&str; 2] = [sheets::GET_SPREADSHEET, "get_values"];

/// Google Sheets' changes, those Jarvis offers (ADR-0146).
const SHEETS: [Change; 4] = [
    Change {
        tool: sheets::APPEND_VALUES,
        step: messages::sheets_append_values_step,
        done: messages::sheets_append_values_done,
    },
    Change {
        tool: sheets::UPDATE_VALUES,
        step: messages::sheets_update_values_step,
        done: messages::sheets_update_values_done,
    },
    Change {
        tool: sheets::UPDATE_FORMULAS,
        step: messages::sheets_update_formulas_step,
        done: messages::sheets_update_formulas_done,
    },
    Change {
        tool: sheets::BATCH_CLEAR_VALUES,
        step: messages::sheets_batch_clear_values_step,
        done: messages::sheets_batch_clear_values_done,
    },
];

/// Google Docs' lookups.
const DOCS_LOOKUPS: [&str; 1] = [docs::READ_DOC];

/// Google Docs' changes, those Jarvis offers (ADR-0148).
const DOCS: [Change; 2] = [
    Change {
        tool: docs::APPEND_TO_DOC,
        step: messages::docs_append_to_doc_step,
        done: messages::docs_append_to_doc_done,
    },
    // The server succeeds even when it finds nothing to replace.
    Change {
        tool: docs::REPLACE_IN_DOC,
        step: messages::docs_replace_in_doc_step,
        done: messages::docs_replace_in_doc_done,
    },
];

/// Google Slides' lookups.
const SLIDES_LOOKUPS: [&str; 2] = [slides::READ_PRESENTATION, slides::READ_SLIDE_PAGE];

/// Google Slides' changes, those Jarvis offers (ADR-0148).
const SLIDES: [Change; 2] = [
    Change {
        tool: slides::ADD_SLIDE,
        step: messages::slides_add_slide_step,
        done: messages::slides_add_slide_done,
    },
    // As for Google Docs, a success may have replaced nothing.
    Change {
        tool: slides::REPLACE_IN_SLIDES,
        step: messages::slides_replace_in_slides_step,
        done: messages::slides_replace_in_slides_done,
    },
];

/// What the user reads of a connection's tool.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Words {
    /// The tool's label, for a change Jarvis knows.
    pub(super) label: Option<ToolLabel>,
    /// Its receipt; `None` for a lookup Jarvis knows.
    pub(super) receipt: Option<Localized>,
}

/// The lookups and the changes Jarvis knows of `server`.
fn known(server: Option<CatalogueId>) -> (&'static [&'static str], &'static [Change]) {
    match server {
        Some(CatalogueId::GoogleCalendar) => (&AGENDA_LOOKUPS, &AGENDA),
        Some(CatalogueId::Gmail) => (&GMAIL_LOOKUPS, &GMAIL),
        Some(CatalogueId::GoogleDrive) => (&DRIVE_LOOKUPS, &DRIVE),
        Some(CatalogueId::GoogleSheets) => (&SHEETS_LOOKUPS, &SHEETS),
        Some(CatalogueId::GoogleDocs) => (&DOCS_LOOKUPS, &DOCS),
        Some(CatalogueId::GoogleSlides) => (&SLIDES_LOOKUPS, &SLIDES),
        None => (&[], &[]),
    }
}

/// The tools of the catalogue's `server` that no table above names: Google
/// added or renamed them, and their receipt says « Fait : Une action en
/// ligne ». None for another server, of which Jarvis knows no tool.
pub(super) fn unnamed(server: Option<CatalogueId>, tools: &[ToolSpec]) -> Vec<&str> {
    if server.is_none() {
        return Vec::new();
    }
    let (lookups, changes) = known(server);
    tools
        .iter()
        .map(|spec| spec.name.as_str())
        .filter(|name| {
            !lookups.contains(name) && !changes.iter().any(|change| change.tool == *name)
        })
        .collect()
}

/// The words of `tool`, of the catalogue's `server` or of another one.
pub(super) fn of(server: Option<CatalogueId>, tool: &str) -> Words {
    let (lookups, changes) = known(server);
    if lookups.contains(&tool) {
        return Words::default();
    }
    let Some(change) = changes.iter().find(|change| change.tool == tool) else {
        return Words {
            label: None,
            receipt: Some(messages::localized(messages::online_action_done)),
        };
    };
    Words {
        label: Some(messages::label(change.step)),
        receipt: Some(messages::localized(change.done)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(server: Option<CatalogueId>, tool: &str) -> Option<String> {
        of(server, tool)
            .receipt
            .map(|receipt| receipt.get(Lang::Fr).to_owned())
    }

    #[test]
    fn a_change_of_the_catalogue_says_what_was_done() {
        let gmail = Some(CatalogueId::Gmail);
        let agenda = Some(CatalogueId::GoogleCalendar);
        assert_eq!(
            receipt(gmail, "create_draft").as_deref(),
            Some("Brouillon créé")
        );
        assert_eq!(
            receipt(agenda, "create_event").as_deref(),
            Some("Événement créé")
        );
        assert_eq!(
            receipt(Some(CatalogueId::GoogleDrive), "share_file").as_deref(),
            Some("Fichier partagé")
        );
        assert_eq!(
            receipt(Some(CatalogueId::GoogleSheets), "batch_clear_values").as_deref(),
            Some("Cases du tableau vidées")
        );
        assert_eq!(
            receipt(Some(CatalogueId::GoogleDocs), "append_to_doc").as_deref(),
            Some("Texte ajouté au document")
        );
        assert_eq!(
            receipt(Some(CatalogueId::GoogleSlides), "add_slide").as_deref(),
            Some("Diapo ajoutée à la présentation")
        );
        let label = of(agenda, "create_event").label.expect("a label");
        assert_eq!(label.get(Lang::Fr), "Créer un événement");
    }

    #[test]
    fn only_a_lookup_jarvis_knows_has_no_receipt() {
        assert_eq!(receipt(Some(CatalogueId::Gmail), "search_threads"), None);
        assert_eq!(
            receipt(Some(CatalogueId::GoogleCalendar), "suggest_time"),
            None
        );
        assert_eq!(
            receipt(Some(CatalogueId::GoogleDrive), "search_files"),
            None
        );
        assert_eq!(receipt(Some(CatalogueId::GoogleSheets), "get_values"), None);
        assert_eq!(receipt(Some(CatalogueId::GoogleDocs), "read_doc"), None);
        assert_eq!(
            receipt(Some(CatalogueId::GoogleSlides), "read_slide_page"),
            None
        );
        for (server, tool) in [
            // Another server's, whatever it says; a tool Google adds later.
            (None, "search_threads"),
            (None, "get_or_create_note"),
            (Some(CatalogueId::Gmail), "get_or_create_label"),
            (Some(CatalogueId::Gmail), "list_events"),
        ] {
            assert_eq!(
                receipt(server, tool).as_deref(),
                Some("Fait : Une action en ligne"),
                "{tool}"
            );
        }
    }

    #[test]
    fn only_a_known_servers_new_tools_are_unnamed() {
        let tools = ["search_threads", "create_draft", "send_later"].map(|name| ToolSpec {
            name: name.to_owned(),
            description: String::new(),
            input_schema: serde_json::json!({ "type": "object" }),
        });
        assert_eq!(unnamed(Some(CatalogueId::Gmail), &tools), ["send_later"]);
        assert_eq!(unnamed(None, &tools), [""; 0]);
    }

    #[test]
    fn no_word_shows_a_tools_name() {
        for change in AGENDA
            .iter()
            .chain(&GMAIL)
            .chain(&DRIVE)
            .chain(&SHEETS)
            .chain(&DOCS)
            .chain(&SLIDES)
        {
            for said in Lang::ALL.map(|lang| [(change.step)(lang), (change.done)(lang)]) {
                for said in said {
                    assert!(!said.is_empty() && !said.contains('_'), "{}", change.tool);
                }
            }
        }
    }
}

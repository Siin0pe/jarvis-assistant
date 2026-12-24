//! What a connection's tool says of itself to the user (ADR-0132). The tools
//! of the catalogue's servers are known by their names, which
//! <https://developers.google.com/workspace/guides/mcp-server-tools> lists:
//! each change has its words, and a lookup has none. Of any other server
//! Jarvis knows nothing: each of its tools has a receipt, whatever its name
//! says, since one too many is better than a change that shows nothing.
//! None of it reaches a permission (`policy.rs`).

use jarvis_protocol::{CatalogueId, Localized, ToolLabel};

/// A tool that changes something, its words in English then in French.
struct Change {
    tool: &'static str,
    /// The step, before it runs and when it did not succeed.
    step: (&'static str, &'static str),
    /// What was done.
    done: (&'static str, &'static str),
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
        step: ("Create an event", "Créer un événement"),
        done: ("Event created", "Événement créé"),
    },
    Change {
        tool: "update_event",
        step: ("Change an event", "Modifier un événement"),
        done: ("Event changed", "Événement modifié"),
    },
    Change {
        tool: "delete_event",
        step: ("Delete an event", "Supprimer un événement"),
        done: ("Event deleted", "Événement supprimé"),
    },
    Change {
        tool: "respond_to_event",
        step: ("Answer an invitation", "Répondre à une invitation"),
        done: ("Invitation answered", "Réponse à l'invitation envoyée"),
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
        step: ("Create a draft", "Créer un brouillon"),
        done: ("Draft created", "Brouillon créé"),
    },
    Change {
        tool: "update_draft",
        step: ("Change a draft", "Modifier un brouillon"),
        done: ("Draft changed", "Brouillon modifié"),
    },
    Change {
        tool: "send_message",
        step: ("Send an email", "Envoyer un mail"),
        done: ("Email sent", "Mail envoyé"),
    },
    Change {
        tool: "reply",
        step: ("Answer an email", "Répondre à un mail"),
        done: ("Answer sent", "Réponse envoyée"),
    },
    Change {
        tool: "forward",
        step: ("Forward an email", "Transférer un mail"),
        done: ("Email forwarded", "Mail transféré"),
    },
    Change {
        tool: "create_label",
        step: ("Create a label", "Créer un libellé"),
        done: ("Label created", "Libellé créé"),
    },
    Change {
        tool: "update_label",
        step: ("Change a label", "Modifier un libellé"),
        done: ("Label changed", "Libellé modifié"),
    },
    Change {
        tool: "create_filter",
        step: ("Create an email filter", "Créer un filtre de mails"),
        done: ("Email filter created", "Filtre de mails créé"),
    },
    Change {
        tool: "update_message_labels",
        step: ("Change an email's labels", "Changer les libellés d'un mail"),
        done: ("Email labels changed", "Libellés du mail changés"),
    },
    Change {
        tool: "label_message",
        step: ("Label an email", "Ajouter un libellé à un mail"),
        done: ("Email labelled", "Libellé ajouté au mail"),
    },
    Change {
        tool: "label_thread",
        step: (
            "Label a conversation",
            "Ajouter un libellé à une conversation",
        ),
        done: ("Conversation labelled", "Libellé ajouté à la conversation"),
    },
    Change {
        tool: "unlabel_message",
        step: (
            "Remove a label from an email",
            "Retirer un libellé d'un mail",
        ),
        done: ("Label removed from the email", "Libellé retiré du mail"),
    },
    Change {
        tool: "unlabel_thread",
        step: (
            "Remove a label from a conversation",
            "Retirer un libellé d'une conversation",
        ),
        done: (
            "Label removed from the conversation",
            "Libellé retiré de la conversation",
        ),
    },
    Change {
        tool: "mark_message_spam",
        step: ("Mark an email as spam", "Signaler un mail comme spam"),
        done: ("Email marked as spam", "Mail signalé comme spam"),
    },
    Change {
        tool: "mark_thread_spam",
        step: (
            "Mark a conversation as spam",
            "Signaler une conversation comme spam",
        ),
        done: (
            "Conversation marked as spam",
            "Conversation signalée comme spam",
        ),
    },
    Change {
        tool: "unmark_message_spam",
        step: ("Take an email out of spam", "Sortir un mail des spams"),
        done: ("Email taken out of spam", "Mail sorti des spams"),
    },
    Change {
        tool: "unmark_thread_spam",
        step: (
            "Take a conversation out of spam",
            "Sortir une conversation des spams",
        ),
        done: (
            "Conversation taken out of spam",
            "Conversation sortie des spams",
        ),
    },
    Change {
        tool: "trash_message",
        step: (
            "Move an email to the trash",
            "Mettre un mail à la corbeille",
        ),
        done: ("Email moved to the trash", "Mail mis à la corbeille"),
    },
    Change {
        tool: "trash_thread",
        step: (
            "Move a conversation to the trash",
            "Mettre une conversation à la corbeille",
        ),
        done: (
            "Conversation moved to the trash",
            "Conversation mise à la corbeille",
        ),
    },
    Change {
        tool: "untrash_message",
        step: (
            "Take an email out of the trash",
            "Sortir un mail de la corbeille",
        ),
        done: ("Email taken out of the trash", "Mail sorti de la corbeille"),
    },
    Change {
        tool: "untrash_thread",
        step: (
            "Take a conversation out of the trash",
            "Sortir une conversation de la corbeille",
        ),
        done: (
            "Conversation taken out of the trash",
            "Conversation sortie de la corbeille",
        ),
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

/// The words of `tool`, of the catalogue's `server` or of another one.
pub(super) fn of(server: Option<CatalogueId>, tool: &str) -> Words {
    let (lookups, changes): (&[&str], &[Change]) = match server {
        Some(CatalogueId::GoogleCalendar) => (&AGENDA_LOOKUPS, &AGENDA),
        Some(CatalogueId::Gmail) => (&GMAIL_LOOKUPS, &GMAIL),
        None => (&[], &[]),
    };
    if lookups.contains(&tool) {
        return Words::default();
    }
    let Some(change) = changes.iter().find(|change| change.tool == tool) else {
        return Words {
            label: None,
            receipt: Some(Localized {
                en: "Done: An action online".to_owned(),
                fr: "Fait : Une action en ligne".to_owned(),
            }),
        };
    };
    Words {
        label: Some(ToolLabel {
            en: change.step.0.to_owned(),
            fr: change.step.1.to_owned(),
        }),
        receipt: Some(Localized {
            en: change.done.0.to_owned(),
            fr: change.done.1.to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(server: Option<CatalogueId>, tool: &str) -> Option<String> {
        of(server, tool).receipt.map(|receipt| receipt.fr)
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
        let label = of(agenda, "create_event").label.expect("a label");
        assert_eq!(label.fr, "Créer un événement");
    }

    #[test]
    fn only_a_lookup_jarvis_knows_has_no_receipt() {
        assert_eq!(receipt(Some(CatalogueId::Gmail), "search_threads"), None);
        assert_eq!(
            receipt(Some(CatalogueId::GoogleCalendar), "suggest_time"),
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
    fn no_word_shows_a_tools_name() {
        for change in AGENDA.iter().chain(&GMAIL) {
            for said in [change.step.0, change.step.1, change.done.0, change.done.1] {
                assert!(!said.is_empty() && !said.contains('_'), "{}", change.tool);
            }
        }
    }
}

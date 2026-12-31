//! What a connection's tool says of itself to the user (ADR-0132), read from
//! the description of the catalogue's service (`KnownServices`). Of any other
//! server Jarvis knows nothing: each of its tools has a receipt, whatever its
//! name says, since one too many is better than a change that shows nothing.
//! None of it reaches a permission (`policy.rs`).

use jarvis_protocol::{KnownServer, Localized, ToolLabel, ToolSpec};

use crate::messages;

/// What the user reads of a connection's tool.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Words {
    /// The tool's label, for a change Jarvis knows.
    pub(super) label: Option<ToolLabel>,
    /// Its receipt; `None` for a lookup Jarvis knows.
    pub(super) receipt: Option<Localized>,
}

/// The tools of the catalogue's `server` that its description does not name:
/// the service added or renamed them, and their receipt says « Fait : Une
/// action en ligne ». None for another server, of which Jarvis knows no tool.
pub(super) fn unnamed<'a>(server: Option<&KnownServer>, tools: &'a [ToolSpec]) -> Vec<&'a str> {
    let Some(server) = server else {
        return Vec::new();
    };
    tools
        .iter()
        .map(|spec| spec.name.as_str())
        .filter(|name| server.tool(name).is_none())
        .collect()
}

/// The words of `tool`, of the catalogue's `server` or of another one.
pub(super) fn of(server: Option<&KnownServer>, tool: &str) -> Words {
    let Some(known) = server.and_then(|server| server.tool(tool)) else {
        return Words {
            label: None,
            receipt: Some(messages::localized(messages::online_action_done)),
        };
    };
    Words {
        label: known.label.clone(),
        receipt: known.receipt.clone(),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::mock::known_services;
    use jarvis_protocol::{KnownTool, Lang};

    use super::*;

    fn receipt(id: &str, tool: &str) -> Option<String> {
        let known = known_services();
        let server = known.service(&jarvis_protocol::CatalogueId::new(id));
        of(server, tool)
            .receipt
            .map(|receipt| receipt.get(Lang::Fr).to_owned())
    }

    #[test]
    fn a_change_of_the_catalogue_says_what_was_done() {
        assert_eq!(
            receipt("gmail", "create_draft").as_deref(),
            Some("Brouillon créé")
        );
        assert_eq!(
            receipt("google_calendar", "create_event").as_deref(),
            Some("Événement créé")
        );
        assert_eq!(
            receipt("google_drive", "share_file").as_deref(),
            Some("Fichier partagé")
        );
        assert_eq!(
            receipt("google_sheets", "batch_clear_values").as_deref(),
            Some("Cases du tableau vidées")
        );
        assert_eq!(
            receipt("google_docs", "append_to_doc").as_deref(),
            Some("Texte ajouté au document")
        );
        assert_eq!(
            receipt("google_slides", "add_slide").as_deref(),
            Some("Diapo ajoutée à la présentation")
        );
        assert_eq!(
            receipt("outlook_calendar", "outlook_create_event").as_deref(),
            Some("Événement créé")
        );
        assert_eq!(
            receipt("outlook_calendar", "outlook_update_event").as_deref(),
            Some("Événement modifié")
        );
        let known = known_services();
        let agenda = known
            .service(&jarvis_protocol::CatalogueId::new("google_calendar"))
            .expect("a service");
        let label = of(Some(agenda), "create_event").label.expect("a label");
        assert_eq!(label.get(Lang::Fr), "Créer un événement");
        assert_eq!(label.get(Lang::En), "Create an event");
        let gmail = known
            .service(&jarvis_protocol::CatalogueId::new("gmail"))
            .expect("gmail");
        let words = of(Some(gmail), "create_draft");
        assert_eq!(
            words.label.as_ref().map(|l| l.get(Lang::En)),
            Some("Create a draft")
        );
        assert_eq!(
            words.receipt.as_ref().map(|r| r.get(Lang::En)),
            Some("Draft created")
        );
        let outlook = known
            .service(&jarvis_protocol::CatalogueId::new("outlook"))
            .expect("outlook");
        let words = of(Some(outlook), "outlook_send_message");
        assert_eq!(
            words.label.as_ref().map(|l| l.get(Lang::Fr)),
            Some("Envoyer un mail")
        );
        assert_eq!(
            words.label.as_ref().map(|l| l.get(Lang::En)),
            Some("Send an e-mail")
        );
        assert_eq!(
            words.receipt.as_ref().map(|r| r.get(Lang::Fr)),
            Some("Mail envoyé")
        );
        assert_eq!(
            words.receipt.as_ref().map(|r| r.get(Lang::En)),
            Some("E-mail sent")
        );
    }

    #[test]
    fn only_a_lookup_jarvis_knows_has_no_receipt() {
        assert_eq!(receipt("gmail", "search_threads"), None);
        assert_eq!(receipt("google_calendar", "suggest_time"), None);
        assert_eq!(receipt("google_drive", "search_files"), None);
        assert_eq!(receipt("google_sheets", "get_values"), None);
        assert_eq!(receipt("google_docs", "read_doc"), None);
        assert_eq!(receipt("google_slides", "read_slide_page"), None);
        assert_eq!(receipt("outlook_calendar", "outlook_list_events"), None);
        assert_eq!(receipt("outlook_calendar", "outlook_get_event"), None);
        for (id, tool) in [
            // Another server's, whatever it says; a tool Google adds later.
            ("unknown", "search_threads"),
            ("unknown", "get_or_create_note"),
            ("gmail", "get_or_create_label"),
            ("gmail", "list_events"),
        ] {
            let known = known_services();
            let server = known.service(&jarvis_protocol::CatalogueId::new(id));
            assert_eq!(
                of(server, tool).receipt.map(|r| r.get(Lang::Fr).to_owned()),
                Some("Fait : Une action en ligne".to_owned()),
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
        let known = known_services();
        let gmail = known
            .service(&jarvis_protocol::CatalogueId::new("gmail"))
            .expect("gmail");
        assert_eq!(unnamed(Some(gmail), &tools), ["send_later"]);
        assert_eq!(unnamed(None, &tools), [""; 0]);
    }

    #[test]
    fn a_tool_keeps_the_words_its_service_declares() {
        let mut server = known_services()
            .servers
            .into_iter()
            .find(|server| server.entry.id.as_str() == "gmail")
            .expect("gmail");
        server.tools = vec![
            KnownTool {
                name: "only_receipt".to_owned(),
                label: None,
                receipt: Some(Localized::en_fr("Done", "Fait")),
                effect: jarvis_protocol::ToolEffect::cautious(),
                card: Vec::new(),
            },
            KnownTool {
                name: "only_label".to_owned(),
                label: Some(ToolLabel::en_fr("Do it", "Le faire")),
                receipt: None,
                effect: jarvis_protocol::ToolEffect::cautious(),
                card: Vec::new(),
            },
        ];
        let receipt = of(Some(&server), "only_receipt");
        assert_eq!(receipt.label, None);
        assert_eq!(
            receipt.receipt.as_ref().map(|r| r.get(Lang::Fr)),
            Some("Fait")
        );
        let label = of(Some(&server), "only_label");
        assert_eq!(
            label.label.as_ref().map(|l| l.get(Lang::Fr)),
            Some("Le faire")
        );
        assert_eq!(label.receipt, None);
    }

    #[test]
    fn no_word_shows_a_tools_name() {
        let known = known_services();
        for server in &known.servers {
            for tool in &server.tools {
                let words = of(Some(server), &tool.name);
                for lang in Lang::ALL {
                    if let Some(label) = &words.label {
                        let said = label.get(lang);
                        assert!(!said.is_empty() && !said.contains('_'), "{}", tool.name);
                    }
                    if let Some(receipt) = &words.receipt {
                        let said = receipt.get(lang);
                        assert!(!said.is_empty() && !said.contains('_'), "{}", tool.name);
                    }
                }
            }
        }
    }
}

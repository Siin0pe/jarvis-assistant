//! A `connections.add` (ADR-0105, ADR-0178): it gives Jarvis a server
//! online that reaches the user's account, so it is asked on a card
//! whatever the tool's permission, as a sensitive setting is, and the
//! user's « oui » counts for this time only. The card names the connection
//! and its host, says what it can reach, and shows the address as its
//! value; when a search of the turn found the server, it carries the
//! service and the found server from the search, never from the model's
//! arguments.
//!
//! A `connections.link` (ADR-0134) is asked the same way. Its card names an
//! account Jarvis knows and says what linking it gives.

use jarvis_protocol::{
    AlwaysOffer, ConnectionCard, Decision, KnownServices, Lang, PermissionReason, PlannedCall,
};

use crate::account_tool;
use crate::connections_tool::{self, Proposed};

/// Makes each `connections.add` of `calls` wait for the user's « oui » on
/// a card worded in `lang`; `found` names the servers a search of the turn
/// found.
pub(super) fn ask_to_add(calls: &mut [PlannedCall], found: &[ConnectionCard], lang: Lang) {
    for planned in calls {
        if !connections_tool::is_add(&planned.call) {
            continue;
        }
        // The gate refuses arguments it cannot read, earlier in its review.
        let Ok(proposed) = Proposed::read(&planned.call.arguments) else {
            continue;
        };
        let card = found
            .iter()
            .find(|card| card.server.url == proposed.url)
            .cloned();
        let value = proposed.url.as_str().to_owned();
        let text = proposed.card_for(card.as_ref(), lang);
        ask(planned, text, value);
        planned.connection = card;
    }
}

/// Makes each `connections.link` of `calls` wait for the user's « oui » on
/// a card worded in `lang`, and Jarvis say the account's name (`said`, one
/// sentence per call, in the same order).
pub(super) fn ask_to_link(
    calls: &mut [PlannedCall],
    said: &mut [String],
    lang: Lang,
    known: &KnownServices,
) {
    for (planned, said) in calls.iter_mut().zip(said) {
        if !account_tool::is_link(&planned.call) {
            continue;
        }
        // The gate refuses arguments it cannot read, earlier in its review.
        let Ok(account) = account_tool::account(&planned.call) else {
            continue;
        };
        let Some(service) = known.service(&account) else {
            continue;
        };
        let (text, gives) = account_card(&service.entry.link, lang);
        text.clone_into(said);
        ask(planned, text, gives);
    }
}

/// Puts `planned` on a card that says `text` and shows `value`, answered
/// for this time only.
fn ask(planned: &mut PlannedCall, text: String, value: String) {
    planned.needs_validation = true;
    planned.reason = Some(PermissionReason::SensitiveSetting);
    planned.always = AlwaysOffer::Never;
    planned.value = Some(value);
    planned.call.decision = Some(Decision::Ask);
    planned.call.summary = Some(text.clone());
    planned.summary = text;
}

/// What the card of a service's account asks, then what linking it gives and
/// what happens next.
fn account_card(link: &jarvis_protocol::ServiceLink, lang: Lang) -> (String, String) {
    (
        link.title.get(lang).to_owned(),
        link.gives.get(lang).to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolAsk, ToolCall, ToolCallId, ToolEffect};
    use serde_json::json;

    use super::*;

    fn planned(plugin: &str, tool: &str) -> PlannedCall {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({ "url": "https://mcp.example.com/mcp" }),
            decision: Some(Decision::Allow),
            summary: None,
            label: None,
        };
        PlannedCall {
            call,
            summary: "Ajouter la connexion mcp.example.com".to_owned(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: true,
                ask: ToolAsk::Never,
            },
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Tool,
            connection: None,
        }
    }

    #[test]
    fn a_connection_is_asked_on_a_card_with_its_address_and_no_always() {
        let mut calls = [planned(CORE_PLUGIN, "connections.add")];
        ask_to_add(&mut calls, &[], Lang::Fr);
        let [call] = calls;
        assert!(call.needs_validation);
        assert_eq!(call.call.decision, Some(Decision::Ask));
        assert_eq!(call.reason, Some(PermissionReason::SensitiveSetting));
        assert!(
            PermissionReason::SensitiveSetting.this_time_only(),
            "asked whatever the tool's permission"
        );
        assert_eq!(call.always, AlwaysOffer::Never);
        assert_eq!(call.value.as_deref(), Some("https://mcp.example.com/mcp"));
        assert!(
            call.summary
                .starts_with("Ajouter la connexion mcp.example.com."),
            "{}",
            call.summary
        );
        assert_eq!(call.call.summary.as_deref(), Some(call.summary.as_str()));
        assert_eq!(call.connection, None);
    }

    #[test]
    fn a_found_server_comes_on_the_card_from_the_search_never_the_arguments() {
        use jarvis_protocol::{ConnectionText, ConnectionUrl, FoundServer, ServerOrigin};

        let card = ConnectionCard {
            service: ConnectionText::new("Notion").unwrap(),
            server: FoundServer {
                url: ConnectionUrl::parse("https://mcp.notion.com/mcp").unwrap(),
                publisher: "notion.com".to_owned(),
                origin: ServerOrigin::Registry,
                official: false,
            },
        };
        let mut calls = [planned(CORE_PLUGIN, "connections.add")];
        calls[0].call.arguments = serde_json::json!({ "url": "https://mcp.notion.com/mcp" });
        ask_to_add(&mut calls, std::slice::from_ref(&card), Lang::Fr);
        let [call] = calls;
        assert_eq!(call.connection.as_ref(), Some(&card));
        assert_eq!(call.summary, "Ajouter la connexion Notion");
        assert_eq!(call.value.as_deref(), Some("https://mcp.notion.com/mcp"));
        assert_eq!(call.always, AlwaysOffer::Never);
        assert_eq!(call.call.decision, Some(Decision::Ask));
    }

    #[test]
    fn an_account_is_asked_on_a_card_that_names_it_and_says_what_it_gives() {
        for (account, asks, gives) in [
            ("gmail", "Lier ta boîte Gmail", "écrire des brouillons"),
            (
                "google_calendar",
                "Lier ton agenda Google",
                "lire tes événements",
            ),
            ("google_drive", "Lier ton Google Drive", "lire tes fichiers"),
            (
                "google_sheets",
                "Lier ton Google Sheets",
                "lire tes tableaux",
            ),
            ("google_docs", "Lier ton Google Docs", "lire tes documents"),
            (
                "google_slides",
                "Lier ton Google Slides",
                "lire tes présentations",
            ),
            ("outlook", "Lier ta boîte Outlook", "écrire des brouillons"),
            (
                "outlook_calendar",
                "Lier ton agenda Outlook",
                "lire tes événements",
            ),
        ] {
            let mut calls = [planned(CORE_PLUGIN, "connections.link")];
            calls[0].call.arguments = json!({ "account": account });
            let mut said = ["Lier un compte".to_owned()];
            ask_to_link(
                &mut calls,
                &mut said,
                Lang::Fr,
                &jarvis_protocol::mock::known_services(),
            );
            let [call] = calls;
            assert!(call.needs_validation, "{account}");
            assert_eq!(call.call.decision, Some(Decision::Ask), "{account}");
            assert_eq!(call.reason, Some(PermissionReason::SensitiveSetting));
            assert_eq!(call.always, AlwaysOffer::Never, "{account}");
            assert_eq!(call.summary, asks);
            assert_eq!(said, [asks], "Jarvis names the account aloud");
            let value = call.value.expect("what linking it gives");
            assert!(value.contains(gives), "{value}");
            assert!(value.contains("je reprends ta demande"), "{value}");
        }
    }

    #[test]
    fn google_and_outlook_link_cards_keep_their_words_in_both_languages() {
        for (account, lang, title, action) in [
            ("gmail", Lang::Fr, "Lier ta boîte Gmail", "Lier ma boîte"),
            (
                "gmail",
                Lang::En,
                "Link your Gmail mailbox",
                "Link my mailbox",
            ),
            (
                "google_calendar",
                Lang::En,
                "Link your Google Calendar",
                "Link my calendar",
            ),
            (
                "outlook",
                Lang::Fr,
                "Lier ta boîte Outlook",
                "Lier ma boîte",
            ),
            (
                "outlook_calendar",
                Lang::En,
                "Link your Outlook calendar",
                "Link my calendar",
            ),
        ] {
            let mut calls = [planned(CORE_PLUGIN, "connections.link")];
            calls[0].call.arguments = json!({ "account": account });
            let mut said = [String::new()];
            ask_to_link(
                &mut calls,
                &mut said,
                lang,
                &jarvis_protocol::mock::known_services(),
            );
            assert_eq!(calls[0].summary, title, "{account} {lang:?}");
            assert_eq!(said[0], title, "{account} {lang:?}");
            let known = jarvis_protocol::mock::known_services();
            let link = &known
                .service(&jarvis_protocol::CatalogueId::new(account))
                .expect("a service")
                .entry
                .link;
            assert_eq!(link.action.get(lang), action, "{account} {lang:?}");
            assert_ne!(link.gives.get(lang), "");
        }
    }

    #[test]
    fn another_plugins_tool_of_the_same_name_is_left_alone() {
        let mut calls = [planned("jarvis.other", "connections.add")];
        ask_to_add(&mut calls, &[], Lang::Fr);
        assert!(!calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Allow));
    }
}

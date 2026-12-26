//! A `connections.add` (ADR-0105): it gives Jarvis a server online that
//! reaches the user's account, so it is asked on a card whatever the
//! tool's permission, as a sensitive setting is, and the user's « oui »
//! counts for this time only. The card names the connection and its host,
//! says what it can reach, and shows the address as its value.
//!
//! A `connections.link` (ADR-0134) is asked the same way. Its card names an
//! account Jarvis knows and says what linking it gives.

use jarvis_protocol::{AlwaysOffer, CatalogueId, Decision, Lang, PermissionReason, PlannedCall};

use crate::account_tool;
use crate::connections_tool::{self, Proposed};

/// Makes each `connections.add` of `calls` wait for the user's « oui » on
/// a card worded in `lang`.
pub(super) fn ask_to_add(calls: &mut [PlannedCall], lang: Lang) {
    for planned in calls {
        if !connections_tool::is_add(&planned.call) {
            continue;
        }
        // The gate refuses arguments it cannot read, earlier in its review.
        let Ok(proposed) = Proposed::read(&planned.call.arguments) else {
            continue;
        };
        let value = proposed.url.as_str().to_owned();
        ask(planned, proposed.card(lang), value);
    }
}

/// Makes each `connections.link` of `calls` wait for the user's « oui » on
/// a card worded in `lang`, and Jarvis say the account's name (`said`, one
/// sentence per call, in the same order).
pub(super) fn ask_to_link(calls: &mut [PlannedCall], said: &mut [String], lang: Lang) {
    for (planned, said) in calls.iter_mut().zip(said) {
        if !account_tool::is_link(&planned.call) {
            continue;
        }
        // The gate refuses arguments it cannot read, earlier in its review.
        let Ok(account) = account_tool::account(&planned.call) else {
            continue;
        };
        let (text, gives) = account_card(account, lang);
        text.clone_into(said);
        ask(planned, text.to_owned(), gives.to_owned());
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

/// What the card of `account` asks, then what linking it gives and what
/// happens next.
const fn account_card(account: CatalogueId, lang: Lang) -> (&'static str, &'static str) {
    match (account, lang) {
        (CatalogueId::Gmail, Lang::Fr) => (
            "Lier ta boîte Gmail",
            "Je pourrai lire et ranger tes mails, écrire des brouillons, et envoyer un mail avec \
             ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, \
             puis je reprends ta demande.",
        ),
        (CatalogueId::Gmail, Lang::En) => (
            "Link your Gmail mailbox",
            "I will be able to read and sort your e-mails, write drafts, and send an e-mail with \
             your approval each time. If Google asks, its page opens in your browser, then I go \
             on with your request.",
        ),
        (CatalogueId::GoogleCalendar, Lang::Fr) => (
            "Lier ton agenda Google",
            "Je pourrai lire tes événements, en créer, les modifier et répondre aux invitations. \
             Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta \
             demande.",
        ),
        (CatalogueId::GoogleCalendar, Lang::En) => (
            "Link your Google Calendar",
            "I will be able to read your events, create and change them, and answer invitations. \
             If Google asks, its page opens in your browser, then I go on with your request.",
        ),
        (CatalogueId::GoogleDrive, Lang::Fr) => (
            "Lier ton Google Drive",
            "Je pourrai chercher et lire tes fichiers, en créer, et modifier ceux que j'ai créés. \
             Partager un fichier ou le mettre à la corbeille demandera ton accord à chaque fois. \
             Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta \
             demande.",
        ),
        (CatalogueId::GoogleDrive, Lang::En) => (
            "Link your Google Drive",
            "I will be able to search and read your files, create some, and change those I \
             created. Sharing a file or moving it to the bin will ask for your approval each \
             time. If Google asks, its page opens in your browser, then I go on with your request.",
        ),
        (CatalogueId::GoogleSheets, Lang::Fr) => (
            "Lier ton Google Sheets",
            "Je pourrai lire tes tableaux et y écrire. Écrire une formule ou vider des cases \
             demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton \
             navigateur, puis je reprends ta demande.",
        ),
        (CatalogueId::GoogleSheets, Lang::En) => (
            "Link your Google Sheets",
            "I will be able to read your spreadsheets and write in them. Writing a formula or \
             clearing cells will ask for your approval each time. If Google asks, its page opens \
             in your browser, then I go on with your request.",
        ),
        (CatalogueId::GoogleDocs, Lang::Fr) => (
            "Lier ton Google Docs",
            "Je pourrai lire tes documents et y ajouter du texte. Remplacer du texte demandera \
             ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, \
             puis je reprends ta demande.",
        ),
        (CatalogueId::GoogleDocs, Lang::En) => (
            "Link your Google Docs",
            "I will be able to read your documents and add text to them. Replacing text will ask \
             for your approval each time. If Google asks, its page opens in your browser, then I \
             go on with your request.",
        ),
        (CatalogueId::GoogleSlides, Lang::Fr) => (
            "Lier ton Google Slides",
            "Je pourrai lire tes présentations et y ajouter des diapos. Remplacer du texte \
             demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton \
             navigateur, puis je reprends ta demande.",
        ),
        (CatalogueId::GoogleSlides, Lang::En) => (
            "Link your Google Slides",
            "I will be able to read your presentations and add slides to them. Replacing text \
             will ask for your approval each time. If Google asks, its page opens in your \
             browser, then I go on with your request.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolCall, ToolCallId};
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
            needs_validation: false,
            value: None,
            folder: None,
            always: AlwaysOffer::Tool,
        }
    }

    #[test]
    fn a_connection_is_asked_on_a_card_with_its_address_and_no_always() {
        let mut calls = [planned(CORE_PLUGIN, "connections.add")];
        ask_to_add(&mut calls, Lang::Fr);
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
        ] {
            let mut calls = [planned(CORE_PLUGIN, "connections.link")];
            calls[0].call.arguments = json!({ "account": account });
            let mut said = ["Lier un compte".to_owned()];
            ask_to_link(&mut calls, &mut said, Lang::Fr);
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
    fn another_plugins_tool_of_the_same_name_is_left_alone() {
        let mut calls = [planned("jarvis.other", "connections.add")];
        ask_to_add(&mut calls, Lang::Fr);
        assert!(!calls[0].needs_validation);
        assert_eq!(calls[0].call.decision, Some(Decision::Allow));
    }
}

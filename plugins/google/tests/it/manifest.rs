//! The manifest is what the core and the permission gate read: six accounts
//! and the tools Google's servers offered, with the effects, cards, receipts
//! and ids they carried before (JAR-728).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use jarvis_protocol::{Lang, MailUse, PluginManifest, PluginPermission, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

fn tool<'a>(manifest: &'a PluginManifest, name: &str) -> &'a jarvis_protocol::ToolPolicy {
    manifest
        .engine
        .as_ref()
        .expect("an engine surface")
        .tools
        .iter()
        .find(|tool| tool.name == name)
        .unwrap_or_else(|| panic!("no tool {name}"))
}

#[test]
fn the_plugin_is_off_declares_its_hosts_and_six_accounts() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.google");
    assert_eq!(manifest.plugin.name.get(Lang::Fr), "Google");
    assert!(!manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    for host in [
        "calendarmcp.googleapis.com",
        "gmailmcp.googleapis.com",
        "drivemcp.googleapis.com",
        "sheetsmcp.googleapis.com",
        "docsmcp.googleapis.com",
        "slidesmcp.googleapis.com",
        "accounts.google.com",
        "oauth2.googleapis.com",
    ] {
        assert!(manifest.plugin.hosts.contains(&host.to_owned()), "{host}");
    }
    let ids: Vec<&str> = manifest
        .accounts
        .iter()
        .map(|account| account.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "google_calendar",
            "gmail",
            "google_drive",
            "google_sheets",
            "google_docs",
            "google_slides",
        ]
    );
    for account in &manifest.accounts {
        assert_eq!(
            account.authorization_url.as_str(),
            "https://accounts.google.com/o/oauth2/v2/auth"
        );
        assert_eq!(
            account.token_url.as_str(),
            "https://oauth2.googleapis.com/token"
        );
        assert_eq!(account.client_id, "${JARVIS_GOOGLE_CLIENT_ID}");
        assert_eq!(
            account
                .authorization_parameters
                .get("access_type")
                .map(String::as_str),
            Some("offline")
        );
        assert_eq!(
            account
                .authorization_parameters
                .get("prompt")
                .map(String::as_str),
            Some("consent")
        );
    }
    assert!(manifest.accounts.iter().any(|account| {
        account
            .scopes
            .iter()
            .any(|scope| scope.ends_with("/auth/gmail.compose"))
    }));
    assert!(
        manifest
            .accounts
            .iter()
            .any(|account| account.scopes == ["https://www.googleapis.com/auth/documents"])
    );
    assert_eq!(
        manifest
            .accounts
            .iter()
            .find(|account| account.id.as_str() == "google_drive")
            .map(|account| account.scopes.clone()),
        Some(vec![
            "https://www.googleapis.com/auth/drive.readonly".to_owned(),
            "https://www.googleapis.com/auth/drive.file".to_owned(),
        ])
    );
}

#[test]
fn the_engine_prepares_its_cards_and_the_agenda_has_a_home_read() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(
        manifest
            .engine
            .as_ref()
            .expect("an engine surface")
            .prepare_cards,
        Some(true)
    );
    let read = manifest
        .home
        .as_ref()
        .and_then(|home| home.read.as_ref())
        .expect("a home read");
    assert_eq!(read.tool, "list_events");
    assert_eq!(
        read.arguments.get("orderBy").map(String::as_str),
        Some("startTime")
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "one table of the manifest's tools, their effects, cards, receipts and ids"
)]
#[test]
fn the_tools_keep_their_effects_cards_receipts_and_ids() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let tools = &manifest.engine.as_ref().expect("an engine surface").tools;
    assert_eq!(tools.len(), 57);
    for tool in tools {
        assert!(tool.untrusted_output, "{}", tool.name);
    }
    for (name, mail) in [
        ("search_threads", Some(MailUse::Reads)),
        ("get_message", Some(MailUse::Reads)),
        ("create_draft", Some(MailUse::Drafts)),
        ("send_message", Some(MailUse::Sends)),
        ("forward", Some(MailUse::Sends)),
        ("create_event", None),
    ] {
        assert_eq!(tool(&manifest, name).mail, mail, "{name}");
    }
    for name in [
        "send_message",
        "forward",
        "create_filter",
        "trash_message",
        "share_file",
        "trash_file",
        "update_formulas",
        "batch_clear_values",
        "replace_in_doc",
        "replace_in_slides",
    ] {
        let effect = tool(&manifest, name).effect;
        assert_eq!(effect.ask, ToolAsk::EachTime, "{name}");
        assert!(!effect.reversible, "{name}");
        assert!(effect.changes, "{name}");
        assert!(effect.leaves, "{name}");
    }
    for name in [
        "search_threads",
        "get_file_metadata",
        "create_event",
        "add_slide",
    ] {
        let effect = tool(&manifest, name).effect;
        assert_eq!(effect.ask, ToolAsk::Default, "{name}");
        assert!(effect.reversible, "{name}");
    }
    for name in [
        "get_event",
        "list_calendars",
        "list_events",
        "search_events",
        "suggest_time",
        "get_draft",
        "get_message",
        "get_thread",
        "list_drafts",
        "list_filters",
        "list_labels",
        "search_threads",
        "get_file_metadata",
        "list_recent_files",
        "read_file_content",
        "search_files",
        "get_spreadsheet",
        "get_values",
        "read_doc",
        "read_presentation",
        "read_slide_page",
    ] {
        let lookup = tool(&manifest, name);
        assert!(lookup.label.is_none(), "{name}");
        assert!(lookup.receipt.is_none(), "{name}");
    }
    let gmail_ids = &tool(&manifest, "get_message").ids;
    for id in ["/messageId", "/threadId", "/draftId", "/replyToMessageId"] {
        assert!(gmail_ids.iter().any(|one| one == id), "{id}");
    }
    assert_eq!(tool(&manifest, "get_event").ids, ["/eventId"]);
    assert_eq!(tool(&manifest, "search_files").ids, [""; 0]);
    assert_eq!(tool(&manifest, "send_message").card.len(), 5);
    assert_eq!(tool(&manifest, "create_draft").card.len(), 5);
    assert_eq!(tool(&manifest, "forward").card.len(), 4);
    assert_eq!(
        tool(&manifest, "send_message")
            .receipt
            .as_ref()
            .map(|text| text.get(Lang::Fr).to_owned()),
        Some("Mail envoyé".to_owned())
    );
    assert_eq!(
        tool(&manifest, "list_events")
            .suggestion
            .as_ref()
            .map(|text| text.get(Lang::Fr).to_owned()),
        Some("Qu'est-ce que j'ai de prévu ?".to_owned())
    );
    assert_eq!(
        tool(&manifest, "search_threads")
            .suggestion
            .as_ref()
            .map(|text| text.get(Lang::En).to_owned()),
        Some("Search my e-mails".to_owned())
    );
}

//! The manifest is what the core and the permission gate read: the two
//! accounts and the eight tools with the effects, cards, receipts and ids
//! the Outlook connection carried before (ADR-0189, JAR-877).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use jarvis_protocol::{Lang, PluginManifest, PluginPermission, ToolAsk};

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
fn the_plugin_is_off_declares_its_hosts_and_its_accounts() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.outlook");
    assert_eq!(manifest.plugin.name.get(Lang::Fr), "Outlook");
    assert!(!manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    assert!(
        manifest
            .plugin
            .hosts
            .contains(&"login.microsoftonline.com".to_owned())
    );
    assert!(
        manifest
            .plugin
            .hosts
            .contains(&"graph.microsoft.com".to_owned())
    );
    let accounts: Vec<_> = manifest
        .accounts
        .iter()
        .map(|account| (account.id.as_str(), account.scopes.clone()))
        .collect();
    assert_eq!(accounts.len(), 4);
    assert_eq!(accounts[0].0, "outlook");
    for scope in ["Mail.ReadWrite", "Mail.Send", "User.Read", "offline_access"] {
        assert!(accounts[0].1.iter().any(|asked| asked == scope), "{scope}");
    }
    assert_eq!(accounts[1].0, "outlook_calendar");
    for scope in ["Calendars.ReadWrite", "User.Read", "offline_access"] {
        assert!(accounts[1].1.iter().any(|asked| asked == scope), "{scope}");
    }
    assert_eq!(accounts[2].0, "outlook_work");
    assert_eq!(accounts[2].1, accounts[0].1);
    assert_eq!(accounts[3].0, "outlook_work_calendar");
    assert_eq!(accounts[3].1, accounts[1].1);
    let tenants = ["consumers", "consumers", "organizations", "organizations"];
    for (account, tenant) in manifest.accounts.iter().zip(tenants) {
        let base = format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0");
        assert_eq!(
            account.authorization_url.as_str(),
            format!("{base}/authorize")
        );
        assert_eq!(account.token_url.as_str(), format!("{base}/token"));
        assert_eq!(account.client_id, "${JARVIS_MICROSOFT_CLIENT_ID}");
    }
}

#[test]
fn the_eight_tools_keep_their_effects_cards_receipts_and_ids() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let names: Vec<&str> = manifest
        .engine
        .as_ref()
        .expect("an engine surface")
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "outlook_search_messages",
            "outlook_get_message",
            "outlook_create_draft",
            "outlook_send_message",
            "outlook_list_events",
            "outlook_get_event",
            "outlook_create_event",
            "outlook_update_event",
        ]
    );
    for &name in &names {
        assert!(tool(&manifest, name).untrusted_output, "{name}");
        assert!(tool(&manifest, name).label.is_some(), "{name}");
        assert!(tool(&manifest, name).summary.is_some(), "{name}");
    }
    // A send names who gets it; a draft and an event never have to.
    assert_eq!(
        addressed(&manifest.engine.as_ref().expect("an engine surface").tools),
        ["outlook_send_message"]
    );
    for name in [
        "outlook_send_message",
        "outlook_create_event",
        "outlook_update_event",
    ] {
        let effect = tool(&manifest, name).effect;
        assert_eq!(effect.ask, ToolAsk::EachTime, "{name}");
        assert!(!effect.reversible, "{name}");
    }
    for name in [
        "outlook_search_messages",
        "outlook_get_message",
        "outlook_create_draft",
        "outlook_list_events",
        "outlook_get_event",
    ] {
        let effect = tool(&manifest, name).effect;
        assert_eq!(effect.ask, ToolAsk::Default, "{name}");
        assert!(effect.reversible, "{name}");
    }
    assert_eq!(tool(&manifest, "outlook_get_message").ids, ["/messageId"]);
    assert_eq!(tool(&manifest, "outlook_get_event").ids, ["/eventId"]);
    assert_eq!(tool(&manifest, "outlook_update_event").ids, ["/eventId"]);
    assert_eq!(tool(&manifest, "outlook_search_messages").card.len(), 2);
    assert_eq!(tool(&manifest, "outlook_get_message").card.len(), 1);
    assert_eq!(tool(&manifest, "outlook_list_events").card.len(), 3);
    assert_eq!(tool(&manifest, "outlook_get_event").card.len(), 1);
    assert_eq!(tool(&manifest, "outlook_create_draft").card.len(), 5);
    assert_eq!(tool(&manifest, "outlook_send_message").card.len(), 5);
    assert_eq!(tool(&manifest, "outlook_create_event").card.len(), 6);
    assert_eq!(tool(&manifest, "outlook_update_event").card.len(), 6);
    assert_eq!(
        tool(&manifest, "outlook_update_event")
            .receipt
            .as_ref()
            .map(|text| text.get(Lang::Fr).to_owned()),
        Some("Événement modifié".to_owned())
    );
    assert_eq!(
        tool(&manifest, "outlook_send_message")
            .receipt
            .as_ref()
            .map(|text| text.get(Lang::En).to_owned()),
        Some("E-mail sent".to_owned())
    );
}

/// The tools whose card names who the action goes to (`CardField::required`).
fn addressed(tools: &[jarvis_protocol::ToolPolicy]) -> Vec<&str> {
    tools
        .iter()
        .filter(|tool| tool.card.iter().any(|field| field.required))
        .map(|tool| tool.name.as_str())
        .collect()
}

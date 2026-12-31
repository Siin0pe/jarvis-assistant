use serde_json::json;

use super::*;

#[test]
fn a_name_is_one_visible_line() {
    assert_eq!(
        cleaned("Frais\u{202e}2026\u{2028}bis").as_deref(),
        Some("Frais 2026 bis")
    );
    assert_eq!(cleaned("Contrat.pdf").as_deref(), Some("Contrat.pdf"));
    assert_eq!(
        cleaned("Budget\u{200b}2026.pdf").as_deref(),
        Some("Budget\u{200b}2026.pdf")
    );
    for invisible in [
        "",
        " \n ",
        "\u{200b}",
        "\u{200d}\u{fe0f}",
        "\u{3164}",
        "\u{2800}",
        " \u{200b} \u{2800}\u{00a0}\u{3164} \u{200d}\u{fe0f} ",
    ] {
        assert_eq!(cleaned(invisible), None, "{invisible:?}");
    }
}

#[test]
fn an_address_is_https_or_http_on_the_loopback() {
    let url = ConnectionUrl::parse("  https://calendarmcp.googleapis.com/mcp/v1 ").unwrap();
    assert_eq!(url.as_str(), "https://calendarmcp.googleapis.com/mcp/v1");
    for local in [
        "http://127.0.0.1:8123/mcp",
        "http://localhost:9/mcp",
        "http://[::1]:7/mcp",
    ] {
        assert!(ConnectionUrl::parse(local).is_ok(), "{local}");
    }
    assert_eq!(
        ConnectionUrl::parse("http://example.com/mcp"),
        Err(ConnectionInputError::NotHttps)
    );
    assert_eq!(
        ConnectionUrl::parse("http://192.168.1.4/mcp"),
        Err(ConnectionInputError::NotHttps)
    );
    assert_eq!(
        ConnectionUrl::parse("ftp://example.com/mcp"),
        Err(ConnectionInputError::NotHttps)
    );
    assert_eq!(
        ConnectionUrl::parse("calendarmcp.googleapis.com"),
        Err(ConnectionInputError::NotAUrl)
    );
}

#[test]
fn an_address_names_its_host() {
    for (address, host) in [
        (
            "https://calendarmcp.googleapis.com/mcp/v1",
            "calendarmcp.googleapis.com",
        ),
        ("https://MCP.Example.com:8443/x?y=1", "mcp.example.com"),
        ("http://127.0.0.1:8123/mcp", "127.0.0.1"),
        ("http://[::1]:7/mcp", "[::1]"),
    ] {
        assert_eq!(ConnectionUrl::parse(address).unwrap().host(), host);
    }
}

#[test]
fn an_address_holds_no_credentials_and_no_fragment() {
    assert_eq!(
        ConnectionUrl::parse("https://me:secret@example.com/mcp"),
        Err(ConnectionInputError::Credentials)
    );
    assert_eq!(
        ConnectionUrl::parse("https://example.com/mcp#tools"),
        Err(ConnectionInputError::Fragment)
    );
    let long = format!(
        "https://example.com/{}",
        "a".repeat(CONNECTION_URL_MAX_BYTES)
    );
    assert_eq!(
        ConnectionUrl::parse(&long),
        Err(ConnectionInputError::UrlTooLong)
    );
}

#[test]
fn a_name_is_trimmed_short_and_on_one_line() {
    assert_eq!(
        ConnectionText::new("  Google Agenda ").unwrap().as_str(),
        "Google Agenda"
    );
    assert_eq!(ConnectionText::new("   "), Err(ConnectionInputError::Empty));
    assert_eq!(
        ConnectionText::new("Agenda\nperso"),
        Err(ConnectionInputError::Control)
    );
    let long = "é".repeat(CONNECTION_TEXT_MAX_CHARS + 1);
    assert_eq!(
        ConnectionText::new(&long),
        Err(ConnectionInputError::TooLong)
    );
    let longest = "é".repeat(CONNECTION_TEXT_MAX_CHARS);
    assert!(ConnectionText::new(&longest).is_ok());
}

#[test]
fn a_connection_refuses_a_field_it_does_not_know_and_a_bad_address() {
    let read = |value: serde_json::Value| serde_json::from_value::<Connection>(value);
    let connection = read(json!({
        "kind": "online",
        "id": "c1",
        "name": "Agenda",
        "url": "https://calendarmcp.googleapis.com/mcp/v1",
        "publisher": "Google",
    }))
    .unwrap();
    assert_eq!(connection.publisher().unwrap().as_str(), "Google");
    assert!(
        read(json!({
            "kind": "online",
            "id": "c1",
            "name": "Agenda",
            "url": "https://calendarmcp.googleapis.com/mcp/v1",
            "publisher": null,
            "token": "abc",
        }))
        .is_err()
    );
    assert!(
        read(json!({
            "kind": "online",
            "id": "c1",
            "name": "Agenda",
            "url": "http://calendarmcp.googleapis.com/mcp/v1",
            "publisher": null,
        }))
        .is_err()
    );
}

#[test]
fn a_local_connection_holds_a_program_arguments_and_variable_names() {
    let connection: Connection = serde_json::from_value(json!({
        "kind": "local",
        "id": "c1",
        "name": "Notes",
        "command": "npx",
        "args": ["-y", "@example/notes"],
        "env": ["NOTES_KEY"],
    }))
    .unwrap();
    assert!(connection.is_local());
    assert_eq!(connection.url(), None);
    assert!(
        serde_json::from_value::<Connection>(json!({
            "kind": "local",
            "id": "c1",
            "name": "Notes",
            "command": "npx",
            "args": [],
            "env": [],
            "url": "https://mcp.example.com/mcp",
        }))
        .is_err()
    );
}

#[test]
fn a_local_program_and_its_variables_keep_their_bounds_and_visible_chars() {
    let command = |text: &str| ConnectionCommand::new(text);
    let arg = |text: &str| ConnectionArgument::new(text);
    assert_eq!(command("   "), Err(ConnectionInputError::Empty));
    assert_eq!(command("npx\nfoo"), Err(ConnectionInputError::Control));
    assert_eq!(command("npx\u{202e}"), Err(ConnectionInputError::Hidden));
    assert_eq!(arg("a\u{200b}b"), Err(ConnectionInputError::Hidden));
    assert!(arg("line\nbreak").is_ok(), "reserved for a .cmd refusal");
    let long = format!("{}{}", "a".repeat(1000), "b".repeat(1000));
    assert!(command(&long).is_ok());
    let args = vec![arg(&"x".repeat(1049)).unwrap()];
    assert_eq!(
        validate_local(&command(&long).unwrap(), &args, &[]),
        Err(ConnectionInputError::ProgramTooLong)
    );
    assert_eq!(
        ConnectionEnvName::new("1KEY"),
        Err(ConnectionInputError::BadEnvName)
    );
    assert_eq!(
        ConnectionEnvName::new("BAD-NAME"),
        Err(ConnectionInputError::BadEnvName)
    );
    assert!(ConnectionEnvName::new("NOTES_KEY").is_ok());
    assert_eq!(
        ConnectionEnvValue::new(&"x".repeat(CONNECTION_ENV_VALUE_MAX_CHARS + 1)),
        Err(ConnectionInputError::EnvValueTooLong)
    );
    // Each non-BMP character takes two UTF-16 code units in Windows' vault.
    let emoji = "😀".repeat(CONNECTION_ENV_VALUE_MAX_CHARS / 2 + 1);
    assert_eq!(
        ConnectionEnvValue::new(&emoji),
        Err(ConnectionInputError::EnvValueTooLong)
    );
    let secret = ConnectionEnvValue::new("s3cr3t-token").unwrap();
    assert!(!format!("{secret:?}").contains("s3cr3t-token"));
    let names: Vec<ConnectionEnvName> = (0..=CONNECTION_ENV_MAX)
        .map(|n| ConnectionEnvName::new(&format!("KEY_{n}")).unwrap())
        .collect();
    assert_eq!(
        validate_local(&command("npx").unwrap(), &[], &names),
        Err(ConnectionInputError::TooManyEnv)
    );
    assert_eq!(
        validate_local(
            &command("npx").unwrap(),
            &[],
            &[
                ConnectionEnvName::new("KEY").unwrap(),
                ConnectionEnvName::new("KEY").unwrap()
            ]
        ),
        Err(ConnectionInputError::DuplicateEnv)
    );
}

#[test]
fn a_connection_owns_its_tools_under_an_id_no_plugin_has() {
    let owner = ConnectionId::new("0190-abc").owner();
    assert_eq!(owner.as_str(), "mcp:0190-abc");
    assert!(!PluginId::new("jarvis.files").as_str().contains(':'));
}

#[test]
fn a_service_icon_is_a_bounded_svg_path() {
    let icon = ServiceIcon::new("  M3 6h18v13H3z  ").unwrap();
    assert_eq!(icon.as_str(), "M3 6h18v13H3z");
    assert_eq!(ServiceIcon::new(""), Err(ConnectionInputError::Empty));
    assert_eq!(
        ServiceIcon::new("M3 6h18v13H3z\"/><script>"),
        Err(ConnectionInputError::BadIcon)
    );
    assert_eq!(
        ServiceIcon::new(&"M".repeat(SERVICE_ICON_MAX_CHARS + 1)),
        Err(ConnectionInputError::TooLong)
    );
    assert!(ServiceIcon::new(&"M".repeat(SERVICE_ICON_MAX_CHARS)).is_ok());
}

#[test]
fn a_state_is_tagged_by_its_status() {
    let failed = ConnectionState::Failed {
        failure: ConnectionFailure::AuthorizationTimedOut,
    };
    assert_eq!(
        serde_json::to_value(&failed).unwrap(),
        json!({ "status": "failed", "failure": "authorization_timed_out" })
    );
    assert_eq!(
        serde_json::to_value(ConnectionState::Disconnected).unwrap(),
        json!({ "status": "disconnected" })
    );
}

#[test]
fn a_catalogue_entry_names_what_it_reads_changes_and_how_it_signs_in() {
    let entry = CatalogueEntry {
        id: CatalogueId::new("google_calendar"),
        name: crate::tool::Localized::en_fr("Google Calendar", "Google Agenda"),
        connection_name: ConnectionText::new("Google Agenda").unwrap(),
        publisher: ConnectionText::new("Google").unwrap(),
        url: ConnectionUrl::parse("https://calendarmcp.googleapis.com/mcp/v1self").unwrap(),
        reads: vec![ConnectionReading::Events, ConnectionReading::FreeTime],
        changes: vec![ConnectionChange::AnswerInvitations],
        sign_in: CatalogueSignIn::ClientOfJarvis,
        summary: crate::tool::Localized::en_fr("Your events", "Tes événements"),
        example: None,
        icon: crate::connection::ServiceIcon::new("M4 6h16v14H4z").unwrap(),
        link: crate::connection::ServiceLink {
            title: crate::tool::Localized::en_fr("Link your calendar", "Lier ton agenda"),
            gives: crate::tool::Localized::en_fr("Read your events", "Lire tes événements"),
            action: crate::tool::Localized::en_fr("Link my calendar", "Lier mon agenda"),
        },
    };
    let wire = json!({
        "id": "google_calendar",
        "name": { "en": "Google Calendar", "fr": "Google Agenda" },
        "connectionName": "Google Agenda",
        "publisher": "Google",
        "url": "https://calendarmcp.googleapis.com/mcp/v1self",
        "reads": ["events", "free_time"],
        "changes": ["answer_invitations"],
        "signIn": "client_of_jarvis",
        "summary": { "en": "Your events", "fr": "Tes événements" },
        "icon": "M4 6h16v14H4z",
        "link": {
            "title": { "en": "Link your calendar", "fr": "Lier ton agenda" },
            "gives": { "en": "Read your events", "fr": "Lire tes événements" },
            "action": { "en": "Link my calendar", "fr": "Lier mon agenda" }
        }
    });
    assert_eq!(serde_json::to_value(&entry).unwrap(), wire);
    assert_eq!(
        serde_json::from_value::<CatalogueEntry>(wire.clone()).unwrap(),
        entry
    );
    let mut unknown = wire;
    unknown["scopes"] = json!([]);
    assert!(serde_json::from_value::<CatalogueEntry>(unknown).is_err());
}

#[test]
fn only_an_https_domain_name_is_a_public_address() {
    let public = |text: &str| ConnectionUrl::parse(text).unwrap().is_public();
    assert!(public("https://mcp.notion.com/mcp"));
    for local in [
        "http://localhost/mcp",
        "https://localhost/mcp",
        "https://mcp.localhost/mcp",
        "https://localhost./mcp",
        "https://192.168.1.1/mcp",
        "https://3232235777/mcp",
        "https://[::1]/mcp",
        "https://router/mcp",
        "https://nas.local/mcp",
        "https://nas.internal/mcp",
        "https://nas.lan/mcp",
        "https://nas.home.arpa/mcp",
        "https://home.arpa/mcp",
        "https://localhost.localdomain/mcp",
    ] {
        assert!(!public(local), "{local}");
    }
}

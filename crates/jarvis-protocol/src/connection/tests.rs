use serde_json::json;

use super::*;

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
        "id": "c1",
        "name": "Agenda",
        "url": "https://calendarmcp.googleapis.com/mcp/v1",
        "publisher": "Google",
    }))
    .unwrap();
    assert_eq!(connection.publisher.unwrap().as_str(), "Google");
    assert!(
        read(json!({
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
            "id": "c1",
            "name": "Agenda",
            "url": "http://calendarmcp.googleapis.com/mcp/v1",
            "publisher": null,
        }))
        .is_err()
    );
}

#[test]
fn a_connection_owns_its_tools_under_an_id_no_plugin_has() {
    let owner = ConnectionId::new("0190-abc").owner();
    assert_eq!(owner.as_str(), "mcp:0190-abc");
    assert!(!PluginId::new("jarvis.files").as_str().contains(':'));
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
        id: CatalogueId::GoogleCalendar,
        name: ConnectionText::new("Google Agenda").unwrap(),
        publisher: ConnectionText::new("Google").unwrap(),
        url: ConnectionUrl::parse("https://calendarmcp.googleapis.com/mcp/v1self").unwrap(),
        reads: vec![ConnectionReading::Events, ConnectionReading::FreeTime],
        changes: vec![ConnectionChange::AnswerInvitations],
        sign_in: CatalogueSignIn::ClientOfJarvis,
    };
    let wire = json!({
        "id": "google_calendar",
        "name": "Google Agenda",
        "publisher": "Google",
        "url": "https://calendarmcp.googleapis.com/mcp/v1self",
        "reads": ["events", "free_time"],
        "changes": ["answer_invitations"],
        "signIn": "client_of_jarvis",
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

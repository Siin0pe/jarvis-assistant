use jarvis_protocol::{PluginId, ToolCallId};
use parking_lot::Mutex;

use super::*;

fn call(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: CONNECTIONS_ADD.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

fn gmail() -> Value {
    json!({ "url": "https://gmailmcp.googleapis.com/mcp/v1" })
}

/// Records what it is asked to add.
#[derive(Default)]
struct Recorder(Mutex<Vec<Proposed>>);

#[async_trait]
impl ConnectionControl for Recorder {
    fn known(&self) -> Vec<KnownConnection> {
        Vec::new()
    }

    fn linkable(&self) -> Vec<LinkableAccount> {
        Vec::new()
    }

    async fn link(self: Arc<Self>, _account: CatalogueId) -> Result<Linking, String> {
        Err("not linked in these tests".to_owned())
    }

    async fn add_proposed(self: Arc<Self>, proposed: Proposed) -> Result<String, String> {
        let name = proposed.name.to_string();
        self.0.lock().push(proposed);
        Ok(format!("{name} added"))
    }
}

fn bound(recorder: &Arc<Recorder>) -> ConnectionLink {
    let link = ConnectionLink::default();
    let control: Arc<dyn ConnectionControl> = Arc::clone(recorder) as _;
    link.bind(Arc::downgrade(&control));
    link
}

#[test]
fn reads_an_address_online_named_after_its_host() {
    assert_eq!(check(&call(gmail())), Ok(()));
    let proposed = Proposed::read(&gmail()).expect("readable");
    assert_eq!(proposed.name.as_str(), "gmailmcp.googleapis.com");
    assert_eq!(
        proposed.url.as_str(),
        "https://gmailmcp.googleapis.com/mcp/v1"
    );
}

#[test]
fn a_program_to_run_is_never_a_connection_the_model_adds() {
    for url in [
        "npx -y @modelcontextprotocol/server-filesystem C:\\",
        "C:\\Tools\\server.exe",
        "file:///C:/Tools/server.exe",
        "stdio://server",
        "http://example.com/mcp",
    ] {
        let arguments = json!({ "url": url });
        assert!(check(&call(arguments)).is_err(), "{url}");
    }
}

#[test]
fn the_arguments_name_no_permission_and_nothing_else() {
    for arguments in [
        json!({}),
        json!({ "url": "https://mcp.example.com/mcp", "name": "Exemple" }),
        json!({ "url": "https://mcp.example.com/mcp", "permission": "allow" }),
        json!({ "url": "https://mcp.example.com/mcp", "tools": { "send": "always" } }),
        json!({ "url": "https://mcp.example.com/mcp", "publisher": "Google" }),
    ] {
        assert!(check(&call(arguments.clone())).is_err(), "{arguments}");
    }
}

#[test]
fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
    let mut other = call(json!({}));
    other.plugin_id = PluginId::new("jarvis.mail");
    assert!(!is_add(&other));
    assert_eq!(check(&other), Ok(()));
}

#[test]
fn the_card_names_the_host_and_what_it_reaches() {
    let proposed =
        Proposed::read(&json!({ "url": "https://mcp.example.com:8443/mcp" })).expect("readable");
    assert_eq!(
        proposed.card(Lang::Fr),
        "Ajouter la connexion mcp.example.com. Elle pourra lire et modifier ce à quoi ton compte \
         lui donne accès."
    );
    assert_eq!(
        proposed.card(Lang::En),
        "Add the mcp.example.com connection. It can read and change what your account gives it \
         access to."
    );
}

#[test]
fn the_tool_is_offered_only_once_something_answers_it() {
    assert!(!ConnectionLink::default().offers_tool());
    let recorder = Arc::new(Recorder::default());
    assert!(bound(&recorder).offers_tool());
}

#[tokio::test]
async fn a_connection_confirmed_on_its_card_is_added() {
    let recorder = Arc::new(Recorder::default());
    let link = bound(&recorder);
    let mut asked = call(gmail());
    asked.decision = Some(Decision::Ask);
    assert_eq!(
        run(&link, &asked).await,
        Ok("gmailmcp.googleapis.com added".to_owned())
    );
    let added = recorder.0.lock().clone();
    assert_eq!(added, [Proposed::read(&gmail()).expect("readable")]);
}

#[tokio::test]
async fn a_connection_the_gate_did_not_ask_is_never_added() {
    let recorder = Arc::new(Recorder::default());
    let link = bound(&recorder);
    for decision in [None, Some(Decision::Allow)] {
        let mut unasked = call(gmail());
        unasked.decision = decision;
        assert!(run(&link, &unasked).await.is_err(), "{decision:?}");
    }
    assert!(recorder.0.lock().is_empty());
}

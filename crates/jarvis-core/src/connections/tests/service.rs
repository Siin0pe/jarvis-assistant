//! A test service is described without changing the core, and an account
//! linked before the description and its saved rule keep working.

use jarvis_protocol::{
    AlwaysOffer, CORE_PLUGIN, CatalogueEntry, CatalogueId, CatalogueSignIn, ConnectionChange,
    ConnectionReading, ConnectionText, ConnectionUrl, Decision, KnownIds, KnownServer,
    KnownServices, KnownTool, Lang, Localized, PermissionRule, PlanId, PlannedCall, PluginId,
    ServiceIcon, ServiceLink, ToolCall, ToolCallId, ToolLabel, ToolPlan, ToolSpec,
};

use super::*;
use crate::connections::policy;

#[tokio::test]
async fn an_account_linked_before_and_its_saved_permission_still_work() {
    let known = known_services();
    let agenda = known
        .servers
        .into_iter()
        .find(|server| server.entry.id == CatalogueId::new("google_calendar"))
        .expect("Google Agenda");
    // An old config.toml kept the French name and the URL; permissions.toml
    // had a rule on the tool, before the service described itself.
    let recorded = Connection::Online {
        id: ConnectionId::new("agenda-1"),
        name: ConnectionText::new("Google Agenda").unwrap(),
        url: agenda.entry.url.clone(),
        publisher: Some(ConnectionText::new("Google").unwrap()),
    };
    let rules = vec![PermissionRule {
        tool: "create_event".to_owned(),
        effect: Decision::Allow,
    }];
    let script = Script {
        tool: Some("create_event"),
        ..Script::default()
    };
    let mut setup = setup_with_rules(rules, script, vec![recorded]);
    let id = ConnectionId::new("agenda-1");
    setup.host.start();
    states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    let (owner, policies) = {
        let attached = setup.servers.attached.lock();
        let (owner, _, policies) = &attached[0];
        let policy = &policies[0];
        assert_eq!(
            policy.label.as_ref().map(|l| l.get(Lang::Fr)),
            Some("Créer un événement")
        );
        assert_eq!(
            policy.receipt.as_ref().map(|r| r.get(Lang::En)),
            Some("Event created")
        );
        (owner.clone(), policies.clone())
    };
    setup.gate.register(&owner, policies);
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: owner.clone(),
        tool: "create_event".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    assert!(
        setup.gate.unasked(call).await.is_some(),
        "the saved « Toujours » still covers the tool"
    );
}

#[test]
fn a_test_service_is_described_without_any_core_line() {
    let known = KnownServices {
        servers: vec![KnownServer {
            entry: CatalogueEntry {
                id: CatalogueId::new("test_service"),
                name: Localized::en_fr("Test Service", "Service de test"),
                connection_name: ConnectionText::new("Service de test").unwrap(),
                publisher: ConnectionText::new("Test").unwrap(),
                url: ConnectionUrl::parse("https://test.example/mcp").unwrap(),
                reads: vec![ConnectionReading::Mail],
                changes: vec![ConnectionChange::SendMail],
                sign_in: CatalogueSignIn::ClientOfJarvis,
                summary: Localized::en_fr("A test service", "Un service de test"),
                example: Some(Localized::en_fr("Try it", "Essaie-le")),
                icon: ServiceIcon::new("M3 6h18v13H3z").unwrap(),
                link: ServiceLink {
                    title: Localized::en_fr("Link test", "Lier le test"),
                    gives: Localized::en_fr("It tests", "Ça teste"),
                    action: Localized::en_fr("Link it", "Le lier"),
                },
            },
            before: None,
            suggestion: None,
            tools: vec![KnownTool {
                name: "do_thing".to_owned(),
                label: Some(ToolLabel::en_fr("Do a thing", "Faire une chose")),
                receipt: Some(Localized::en_fr("Thing done", "Chose faite")),
                effect: jarvis_protocol::ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: true,
                    ask: jarvis_protocol::ToolAsk::Default,
                },
                card: Vec::new(),
            }],
            ids: KnownIds {
                required: false,
                except: Vec::new(),
            },
            mailbox: false,
            linked_note: Some(Localized::new(" A test note.")),
        }],
        official: Vec::new(),
    };
    let server = &known.servers[0];
    let spec = ToolSpec {
        name: "do_thing".to_owned(),
        description: String::new(),
        input_schema: serde_json::json!({ "type": "object" }),
    };
    let policy = policy::for_tool(Some(server), &spec);
    assert_eq!(
        policy.label.as_ref().map(|l| l.get(Lang::Fr)),
        Some("Faire une chose")
    );
    assert_eq!(
        policy.receipt.as_ref().map(|r| r.get(Lang::Fr)),
        Some("Chose faite")
    );
    assert_eq!(
        crate::account_tool::account_name(&CatalogueId::new("test_service"), Lang::Fr, &known),
        Some("Service de test".to_owned())
    );
    let plan = ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new(CORE_PLUGIN),
                tool: crate::account_tool::CONNECTIONS_LINK.to_owned(),
                arguments: serde_json::json!({ "account": "test_service" }),
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: String::new(),
            read_only: false,
            reason: None,
            effect: jarvis_protocol::ToolEffect {
                changes: true,
                reversible: true,
                leaves: true,
                ask: jarvis_protocol::ToolAsk::Never,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: String::new(),
        untrusted_sources: Vec::new(),
    };
    assert_eq!(
        crate::account_tool::link_label(&plan, &known),
        Some(Localized::en_fr("Link it", "Le lier"))
    );
}

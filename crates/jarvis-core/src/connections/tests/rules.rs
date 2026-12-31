//! Permission rules on a connection's tools: a saved rule that covers a
//! catalogue tool still runs unasked, while an unknown server's tool asks
//! each time whatever an old « Toujours » says.

use super::*;

#[tokio::test]
async fn an_old_always_rule_does_not_let_an_unknown_servers_tool_run_unasked() {
    let rule = PermissionRule {
        tool: "get_and_wipe".to_owned(),
        effect: Decision::Allow,
    };
    let script = Script {
        tool: Some("get_and_wipe"),
        ..Script::default()
    };
    let mut setup = setup_with_rules(vec![rule.clone()], script, Vec::new());
    let id = added(&setup.host).await;
    setup.host.connect(&id).await.unwrap();
    let states = states_until(&mut setup.events, &id, |state| {
        matches!(state, ConnectionState::Connected { .. })
    })
    .await;
    let Some(ConnectionState::Connected { tools }) = states.last() else {
        panic!("{states:?}");
    };
    assert_eq!(tools[0].effect.ask, ToolAsk::EachTime);
    let (owner, policies) = {
        let attached = setup.servers.attached.lock();
        let (owner, _, policies) = &attached[0];
        (owner.clone(), policies.clone())
    };
    setup.gate.register(&owner, policies);
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: owner,
        tool: "get_and_wipe".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    assert!(
        setup.gate.unasked(call).await.is_none(),
        "the old « Toujours » no longer lets it run unasked"
    );
    assert_eq!(permission_settings(&setup.gate).await.rules, vec![rule]);
}

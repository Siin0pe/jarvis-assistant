//! An identifier the model passes must come from a tool result of the turn
//! (ADR-0112): a reminder cancelled by an id the model made up never
//! reaches the plugin, and the model is told to list first.

use crate::support::{fakes, permissions};

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use fakes::{
    Behavior, FakeGate, FakeTools, agent, calls, context, returns, returns_named, run, says, status,
};
use jarvis_core::{AgentLoop, EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, Verdict};
use jarvis_protocol::{
    AlwaysOffer, CONNECTION_OWNER_PREFIX, ChatMessage, CommandOutcome, Decision, Engine,
    EngineEvent, Event, EventEnvelope, Lang, Localized, PermissionReason, PermissionSettings,
    PluginEngineSpec, PluginId, ToolCall, ToolCallId, ToolPolicy, Turn, TurnContext, TurnId,
    TurnStatus, UserDecision, UserInput,
};
use tokio::sync::broadcast::Receiver;
use tokio_util::sync::CancellationToken;

const ID: &str = "01a274e3-32bc-7260-923e-694e162af318";
const LISTED: &str = "- 01a274e3-32bc-7260-923e-694e162af318: « Rendez-vous » (once)";
const CANCEL_LISTED: &str = r#"{"id":"01a274e3-32bc-7260-923e-694e162af318"}"#;

fn gate() -> Arc<FakeGate> {
    Arc::new(FakeGate {
        ids: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    })
}

#[tokio::test]
async fn an_id_made_up_never_reaches_the_plugin_and_a_listed_one_does() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns(LISTED)),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let events = run(
        &agent(&model, &tools, &gate()),
        context("annule mon rendez-vous", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.list", "reminders.cancel"]);
    // The model reads why its first call did not run.
    let told = model.requests()[1]
        .messages
        .iter()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(!told.contains("r1"), "{told}");
    assert!(told.contains("lists them first"), "{told}");
}

#[tokio::test]
async fn an_id_from_an_earlier_turn_is_listed_again() {
    // Past turns reach the model as text: the id said there was not read
    // from a tool of this request.
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns(LISTED)),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let events = run(
        &agent(&model, &tools, &gate()),
        context("annule-le", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["reminders.list", "reminders.cancel"]);
}

async fn cancel_after_listing(list: fakes::Behavior) -> (Vec<EngineEvent>, Arc<FakeGate>) {
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", list),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = gate();
    let events = run(
        &agent(&model, &tools, &gate),
        context("annule mon rendez-vous", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    (events, gate)
}

#[tokio::test]
async fn a_text_line_alone_does_not_name_the_next_card() {
    let (_, gate) = cancel_after_listing(returns(LISTED)).await;
    let named = gate.named.lock();
    assert_eq!(named.len(), 2);
    assert!(named[1].is_empty(), "{:?}", named[1]);
}

#[tokio::test]
async fn the_typed_names_of_a_result_name_the_next_card_and_leave_the_event() {
    let (events, gate) = cancel_after_listing(returns_named(LISTED, &[(ID, "Nom typé")])).await;
    let named = gate.named.lock();
    assert_eq!(
        named[1].values().next().map(String::as_str),
        Some("Nom typé")
    );
    drop(named);
    let results: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some(result),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 2);
    for result in results {
        assert!(result.names.is_none());
        let wire = serde_json::to_value(result).unwrap();
        assert!(!wire.as_object().unwrap().contains_key("names"), "{wire}");
        assert!(!wire.to_string().contains("Nom typé"), "{wire}");
    }
}

#[tokio::test]
async fn a_listing_of_another_plugin_does_not_name_the_card() {
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.notes",
            "reminders.list",
            returns_named(LISTED, &[(ID, "Rendez-vous")]),
        ),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = gate();
    let events = run(
        &agent(&model, &tools, &gate),
        context("annule mon rendez-vous", vec![]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert!(gate.named.lock()[1].is_empty());
}

fn turn_context(id: &str, request: &str, history: Vec<Turn>) -> TurnContext {
    let mut ctx = context(request, history);
    ctx.turn.id = TurnId::new(id);
    ctx
}

fn recorded_turn(id: &str, request: &str, events: &[EngineEvent]) -> Turn {
    let mut output = String::new();
    let mut tool_calls = Vec::new();
    let mut tool_results = Vec::new();
    for event in events {
        match event {
            EngineEvent::TextDelta(text) => output.push_str(text),
            EngineEvent::ToolUse(call) | EngineEvent::ToolRefused(call) => {
                tool_calls.push(call.clone());
            }
            EngineEvent::ToolResult { result, .. } => tool_results.push(result.clone()),
            _ => {}
        }
    }
    Turn {
        tool_calls,
        tool_results,
        ..fakes::turn(
            id,
            UserInput::Text {
                attachments: None,
                text: request.to_owned(),
            },
            &output,
        )
    }
}

fn reminder_policies() -> Vec<ToolPolicy> {
    let base = ToolPolicy {
        name: String::new(),
        effect: permissions::CHANGE_EFFECT,
        confirm_when: None,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    };
    vec![
        ToolPolicy {
            name: "reminders.list".to_owned(),
            effect: permissions::READ_EFFECT,
            summary: Some(Localized::en_fr("List the reminders", "Lister les rappels")),
            ..base.clone()
        },
        ToolPolicy {
            name: "reminders.update".to_owned(),
            ids: vec!["/id".to_owned()],
            summary: Some(Localized::en_fr("Change a reminder", "Modifier un rappel")),
            ..base
        },
    ]
}

fn reminders_gate(
    settings: PermissionSettings,
) -> std::io::Result<(PermissionGate, Receiver<EventEnvelope>)> {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let gate = PermissionGate::new(
        bus,
        Arc::new(permissions::Paths),
        Arc::new(permissions::Saved::default()),
        OwnFolders {
            data: permissions::DATA,
            models: permissions::MODELS,
            installation: &[permissions::INSTALLATION],
        },
        settings,
        Arc::new(jarvis_protocol::mock::known_services()),
    )?;
    Ok((gate, events))
}

/// An id from an earlier turn of a built-in plugin is replayed as `{id: name}`,
/// accepted for a change without re-listing, and forces a confirmation card
/// naming the object with no « always », even when the tool is set to
/// « Toujours » (ADR-0184).
#[tokio::test]
async fn an_earlier_plugin_id_is_replayed_and_forces_a_named_card_even_on_always() {
    let (gate, mut events) = reminders_gate(permissions::allowing(&["reminders.update"])).unwrap();
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        says(&["Tu as un rappel."]),
        calls(&[("reminders.update", CANCEL_LISTED)]),
        says(&["C'est décalé."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.reminders",
            "reminders.list",
            returns_named(LISTED, &[(ID, "Appeler le garage")]),
        ),
        ("jarvis.reminders", "reminders.update", returns("updated")),
    ]);
    let engine = Arc::new(AgentLoop::new(
        model.clone(),
        tools.clone(),
        Arc::new(gate.clone()),
    ));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.reminders"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: reminder_policies(),
        })
        .await
        .unwrap();

    let first_events = run(
        &engine,
        turn_context("t1", "Quels sont mes rappels ?", vec![]),
    )
    .await;
    assert_eq!(status(&first_events).0, TurnStatus::Done);
    let first_turn = recorded_turn("t1", "Quels sont mes rappels ?", &first_events);

    let second = tokio::spawn({
        let engine = Arc::clone(&engine);
        async move {
            run(
                &engine,
                turn_context("t2", "Décale le rappel du garage", vec![first_turn]),
            )
            .await
        }
    });

    let request = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionRequest { request } = events.recv().await.unwrap().event {
                return request;
            }
        }
    })
    .await
    .expect("forced confirmation card");

    assert_eq!(request.always, AlwaysOffer::Never);
    assert_eq!(request.plan.calls.len(), 1);
    let planned = &request.plan.calls[0];
    assert!(planned.needs_validation);
    assert_eq!(planned.reason, Some(PermissionReason::EarlierId));
    assert_eq!(
        planned.summary,
        "Modifier un rappel : « Appeler le garage »"
    );

    assert_eq!(
        permissions::decide(&gate, &request.plan, UserDecision::AllowOnce, Vec::new()).await,
        CommandOutcome::Accepted
    );
    let second_events = second.await.unwrap();
    assert_eq!(status(&second_events).0, TurnStatus::Done);
    // Updated directly without listing again.
    assert_eq!(tools.called(), ["reminders.list", "reminders.update"]);

    // Turn 2's prompt replayed `{id: name}`, never the dated result text.
    let requests = model.requests();
    let replayed: Vec<&str> = requests[2]
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(replayed.len(), 1);
    assert!(replayed[0].contains(ID), "{replayed:?}");
    assert!(replayed[0].contains("Appeler le garage"), "{replayed:?}");
    assert!(!replayed[0].contains("(once)"), "{replayed:?}");
}

/// « Jamais » on a tool stays refused even when the call uses an earlier id
/// (ADR-0184).
#[tokio::test]
async fn a_tool_set_to_never_stays_refused_with_an_earlier_id() {
    let (gate, _) = reminders_gate(permissions::with_rules(vec![permissions::whole(
        "reminders.update",
        Decision::Deny,
    )]))
    .unwrap();
    gate.register(&PluginId::new("jarvis.reminders"), reminder_policies());

    let call = ToolCall {
        id: ToolCallId::new("t2.1"),
        plugin_id: PluginId::new("jarvis.reminders"),
        tool: "reminders.update".to_owned(),
        arguments: serde_json::json!({ "id": ID }),
        decision: None,
        summary: None,
        label: None,
    };
    let named = HashMap::from([(call.id.clone(), "Appeler le garage".to_owned())]);
    let earlier_ids = [call.id.clone()];
    let facts = PlanFacts {
        lang: Lang::Fr,
        untrusted_sources: &[],
        settings_now: &HashMap::new(),
        plugins_off: &HashMap::new(),
        named: &named,
        earlier_ids: &earlier_ids,
        found: &[],
    };
    let reviewed = gate
        .review(
            &TurnId::new("t2"),
            vec![call],
            &facts,
            &CancellationToken::new(),
        )
        .await;
    assert_eq!(reviewed.len(), 1);
    assert!(matches!(reviewed[0].verdict, Verdict::Refuse { .. }));
}

/// An untrusted tool (`system.programs`, `files.read`) or a failed call never
/// replays its names or text into a later turn.
#[tokio::test]
async fn an_untrusted_or_failed_result_never_replays_its_names() {
    let gate = Arc::new(FakeGate {
        ids: vec![
            "system.close_window".to_owned(),
            "reminders.cancel".to_owned(),
        ],
        untrusted: vec!["system.programs".to_owned(), "files.read".to_owned()],
        ..FakeGate::default()
    });
    let model = fakes::model(vec![
        calls(&[
            ("system.programs", "{}"),
            ("files.read", "{}"),
            ("reminders.list", "{}"),
        ]),
        says(&["Voilà."]),
        calls(&[("system.close_window", r#"{"id":"w1"}"#)]),
        says(&["Je dois d'abord relister."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.system",
            "system.programs",
            returns_named("- w1: « Notes »", &[("w1", "Notes")]),
        ),
        ("jarvis.files", "files.read", returns(LISTED)),
        (
            "jarvis.reminders",
            "reminders.list",
            Behavior::Fails("boom".to_owned()),
        ),
        ("jarvis.system", "system.close_window", returns("closed")),
    ]);
    let engine = agent(&model, &tools, &gate);

    let first_events = run(&engine, turn_context("t1", "Fenêtres et fichier", vec![])).await;
    assert_eq!(status(&first_events).0, TurnStatus::Done);
    let first_turn = recorded_turn("t1", "Fenêtres et fichier", &first_events);

    let second_events = run(&engine, turn_context("t2", "Ferme Notes", vec![first_turn])).await;
    assert_eq!(status(&second_events).0, TurnStatus::Done);
    assert_eq!(
        tools.called(),
        ["system.programs", "files.read", "reminders.list"]
    );

    // Neither `w1`/`Notes` nor the file content reached Turn 2's prompt.
    let requests = model.requests();
    let turn2_tools: Vec<&str> = requests[2]
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for text in &turn2_tools {
        assert!(!text.contains("w1"), "{text}");
        assert!(!text.contains("Notes"), "{text}");
        assert!(!text.contains(ID), "{text}");
    }
}

/// When the context budget drops an earlier turn, its replayed ids leave with
/// it and are no longer accepted.
#[tokio::test]
async fn a_past_turn_dropped_by_the_context_budget_no_longer_supplies_its_ids() {
    let gate = Arc::new(FakeGate {
        ids: vec!["reminders.cancel".to_owned()],
        ..FakeGate::default()
    });
    let long_answer = "x".repeat(12_000);
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        says(&[&long_answer]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", CANCEL_LISTED)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.reminders",
            "reminders.list",
            returns_named(LISTED, &[(ID, "Appeler le garage")]),
        ),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let engine = agent(&model, &tools, &gate);

    let first_events = run(&engine, turn_context("t1", "Liste mes rappels", vec![])).await;
    assert_eq!(status(&first_events).0, TurnStatus::Done);
    let first_turn = recorded_turn("t1", "Liste mes rappels", &first_events);

    let mut second_ctx = turn_context("t2", "Annule le rappel", vec![first_turn]);
    // Budget = 4096 * 24000 / 32768 = 3000 tokens < 4000 tokens of Turn 1.
    second_ctx.profile.ctx_size = 4_096;
    let second_events = run(&engine, second_ctx).await;
    assert_eq!(status(&second_events).0, TurnStatus::Done);
    // Turn 1 was dropped, so Turn 2 had to list before cancelling.
    assert_eq!(
        tools.called(),
        ["reminders.list", "reminders.list", "reminders.cancel"]
    );
}

/// Online accounts stay on ADR-0180: their earlier ids serve lookups without
/// forcing a card, and never allow a change.
#[tokio::test]
async fn an_online_account_keeps_earlier_ids_read_only() {
    let online_owner = format!("{CONNECTION_OWNER_PREFIX}1");
    let gate = Arc::new(FakeGate {
        ids: vec!["get_message".to_owned(), "trash_message".to_owned()],
        reads: vec!["get_message".to_owned()],
        ..FakeGate::default()
    });
    let model = fakes::model(vec![
        calls(&[("search_threads", "{}")]),
        says(&["Tu as un mail Facture."]),
        calls(&[("get_message", r#"{"id":"msg-1"}"#)]),
        calls(&[("trash_message", r#"{"id":"msg-1"}"#)]),
        says(&["Je dois relister avant de supprimer."]),
    ]);
    let tools = FakeTools::new(&[
        (
            &online_owner,
            "search_threads",
            returns(r#"{"threads":[{"id":"msg-1","subject":"Facture"}]}"#),
        ),
        (&online_owner, "get_message", returns("Contenu")),
        (&online_owner, "trash_message", returns("trashed")),
    ]);
    let engine = agent(&model, &tools, &gate);

    let first_events = run(&engine, turn_context("t1", "Lis mes mails", vec![])).await;
    assert_eq!(status(&first_events).0, TurnStatus::Done);
    let first_turn = recorded_turn("t1", "Lis mes mails", &first_events);

    let second_events = run(
        &engine,
        turn_context("t2", "Ouvre puis supprime le premier", vec![first_turn]),
    )
    .await;
    assert_eq!(status(&second_events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["search_threads", "get_message"]);
    // `get_message` is a lookup, so it never entered `earlier_ids`.
    assert!(gate.earlier_ids.lock().iter().all(Vec::is_empty));
}

/// A free-text name never counts as an earlier id, and an id also read in the
/// current turn is not treated as earlier (no forced card, fresh name kept).
#[tokio::test]
async fn a_free_text_name_is_not_an_id_and_a_current_turn_id_forces_no_card() {
    let gate = Arc::new(FakeGate {
        ids: vec!["notes.remove".to_owned(), "reminders.update".to_owned()],
        ..FakeGate::default()
    });
    let model = fakes::model(vec![
        calls(&[("reminders.list", "{}")]),
        says(&["Tu as un rappel."]),
        // `n2` appears only in the reminder's free-text name -> refused.
        calls(&[("notes.remove", r#"{"id":"n2"}"#)]),
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.update", CANCEL_LISTED)]),
        says(&["Mis à jour."]),
    ]);
    let tools = FakeTools::new(&[
        (
            "jarvis.reminders",
            "reminders.list",
            returns_named(LISTED, &[(ID, "Appeler le garage n2")]),
        ),
        ("jarvis.notes", "notes.remove", returns("removed")),
        ("jarvis.reminders", "reminders.update", returns("updated")),
    ]);
    let engine = agent(&model, &tools, &gate);

    let first_events = run(&engine, turn_context("t1", "Mes rappels", vec![])).await;
    assert_eq!(status(&first_events).0, TurnStatus::Done);
    let first_turn = recorded_turn("t1", "Mes rappels", &first_events);

    let second_events = run(&engine, turn_context("t2", "Modifie-le", vec![first_turn])).await;
    assert_eq!(status(&second_events).0, TurnStatus::Done);
    assert_eq!(
        tools.called(),
        ["reminders.list", "reminders.list", "reminders.update"]
    );
    // Re-listed in the current turn: `reminders.update` has no forced earlier id.
    let last_earlier = gate.earlier_ids.lock().last().cloned().unwrap_or_default();
    assert!(last_earlier.is_empty(), "{last_earlier:?}");
    let last_named = gate.named.lock().last().cloned().unwrap_or_default();
    assert_eq!(
        last_named.values().next().map(String::as_str),
        Some("Appeler le garage n2")
    );
}

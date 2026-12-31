//! End-to-end tests of turn speech pacing with the scripted model (JAR-450,
//! ADR-0118):
//! - a short turn with several tools speaks only the final answer;
//! - a long multi-tool turn with no slow tool speaks only the final answer;
//! - a wait announcement whose step finishes before playback starts is dropped;
//! - an action that needs confirmation is always spoken aloud before the card.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::permissions as perm;

use std::sync::Arc;
use std::time::Duration;

use fakes::{Answer, Behavior, FakeTools, calls, finished, model, returns, says, text};
use jarvis_core::{AgentLoop, EventBus, Orchestrator, OwnFolders, PermissionGate};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    ChatEvent, Engine, FinishReason, Localized, PluginEngineSpec, PluginId, RequestedToolCall,
    ToolEffect, ToolPolicy, UserDecision,
};
use support::{ask, setup_engine_on, until_ended};

fn policy_changes(name: &str, fr_summary: &str, effect: ToolEffect) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
        summary: Some(Localized::en_fr(fr_summary, fr_summary)),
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
    }
}

fn policy_slow_read(name: &str, fr_slow: &str) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        effect: perm::READ_EFFECT,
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
        slow: Some(Localized::en_fr(fr_slow, fr_slow)),
        label: None,
        receipt: None,
        suggestion: None,
        card: Vec::new(),
    }
}

fn text_then_call(parts: &[&str], tool: &str, arguments: &str) -> Answer {
    let mut events: Vec<ChatEvent> = text(parts);
    events.push(finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: tool.to_owned(),
            arguments: arguments.to_owned(),
        }],
    ));
    Answer::Events(events)
}

async fn wire(
    answers: Vec<Answer>,
    tools: Arc<FakeTools>,
    policies: Vec<ToolPolicy>,
) -> (
    Arc<Orchestrator>,
    Arc<MockVoiceLink>,
    PermissionGate,
    tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(perm::Paths),
        Arc::new(perm::Saved::default()),
        OwnFolders {
            data: perm::DATA,
            models: perm::MODELS,
            installation: &[perm::INSTALLATION],
        },
        perm::settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(AgentLoop::new(
        model(answers),
        tools,
        Arc::new(gate.clone()),
    ));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.test"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: policies,
        })
        .await
        .unwrap();
    let orchestrator = setup_engine_on(engine, voice.clone(), bus, true);
    (orchestrator, voice, gate, events)
}

fn spoken_texts(voice: &MockVoiceLink) -> Vec<String> {
    voice
        .spoken()
        .into_iter()
        .map(|(_, text, _)| text)
        .collect()
}

/// Waits for `TurnEnded` on a paused clock where tools run longer than
/// `support::until_ended`'s 5 s timeout.
async fn wait_ended(
    events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    turn_id: &jarvis_protocol::TurnId,
) {
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if envelope.turn_id.as_ref() == Some(turn_id)
                && matches!(envelope.event, jarvis_protocol::Event::TurnEnded { .. })
            {
                return;
            }
        }
    })
    .await
    .expect("turn did not end");
}

#[tokio::test]
async fn a_short_multi_tool_turn_speaks_nothing_between_its_tools() {
    let tools = FakeTools::new(&[
        ("jarvis.test", "notes.create", returns("created")),
        ("jarvis.test", "notes.tag", returns("tagged")),
    ]);
    let answers = vec![
        // The text before call 1 goes out as it comes. Words between call 1
        // and call 2 that close no sentence wait, and the call drops them. A full
        // sentence between two tools would go out, as an answer after a tool
        // streams from its first sentence (ENF-01).
        text_then_call(&["Je crée ta note."], "notes.create", "{}"),
        text_then_call(&["J'ajoute le tag"], "notes.tag", "{}"),
        says(&["Ta note est créée et taguée."]),
    ];
    let policies = vec![
        policy_changes("notes.create", "Créer la note", perm::CHANGE_EFFECT),
        policy_changes("notes.tag", "Taguer la note", perm::CHANGE_EFFECT),
    ];

    let (orchestrator, voice, _gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator
        .submit(ask("Crée et tague une note"))
        .await
        .unwrap();
    until_ended(&mut events, &turn_id).await;

    assert_eq!(
        spoken_texts(&voice),
        ["Je crée ta note.", "Ta note est créée et taguée."]
    );
}

#[tokio::test(start_paused = true)]
async fn a_long_multi_tool_turn_speaks_only_the_answer() {
    let tools = FakeTools::new(&[
        (
            "jarvis.test",
            "notes.create",
            Behavior::Takes(
                Duration::from_secs(7),
                vec![jarvis_protocol::ToolContent::Text {
                    text: "created".to_owned(),
                }],
            ),
        ),
        (
            "jarvis.test",
            "notes.tag",
            Behavior::Takes(
                Duration::from_secs(7),
                vec![jarvis_protocol::ToolContent::Text {
                    text: "tagged".to_owned(),
                }],
            ),
        ),
    ]);
    let answers = vec![
        calls(&[("notes.create", "{}")]),
        calls(&[("notes.tag", "{}")]),
        says(&["C'est prêt."]),
    ];
    let policies = vec![
        policy_changes("notes.create", "Créer la note", perm::CHANGE_EFFECT),
        policy_changes("notes.tag", "Taguer la note", perm::CHANGE_EFFECT),
    ];

    let (orchestrator, voice, _gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator
        .submit(ask("Fais le travail long"))
        .await
        .unwrap();
    wait_ended(&mut events, &turn_id).await;

    assert_eq!(spoken_texts(&voice), ["C'est prêt."]);
}

#[tokio::test(start_paused = true)]
async fn a_slow_tool_says_its_sentence_once_per_turn() {
    let tools = FakeTools::new(&[
        (
            "jarvis.test",
            "screen.look",
            Behavior::Takes(
                Duration::from_secs(10),
                vec![jarvis_protocol::ToolContent::Text {
                    text: "screen".to_owned(),
                }],
            ),
        ),
        ("jarvis.test", "notes.create", returns("created")),
    ]);
    let answers = vec![
        calls(&[("screen.look", "{}")]),
        calls(&[("notes.create", "{}")]),
        says(&["J'ai noté ce qui est à l'écran."]),
    ];
    let policies = vec![
        policy_slow_read("screen.look", "Je regarde ton écran."),
        policy_changes("notes.create", "Créer la note", perm::CHANGE_EFFECT),
    ];

    let (orchestrator, voice, _gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator
        .submit(ask("Note ce qu'il y a sur l'écran"))
        .await
        .unwrap();
    wait_ended(&mut events, &turn_id).await;

    assert_eq!(
        spoken_texts(&voice),
        ["Je regarde ton écran.", "J'ai noté ce qui est à l'écran."]
    );
}

#[tokio::test]
async fn a_late_wait_announcement_is_dropped_once_its_step_ends() {
    let tools = FakeTools::new(&[("jarvis.test", "screen.look", returns("screen"))]);
    let answers = vec![calls(&[("screen.look", "{}")]), says(&["Je vois un mail."])];
    let policies = vec![policy_slow_read("screen.look", "Je regarde ton écran.")];

    let (orchestrator, voice, _gate, mut events) = wire(answers, tools, policies).await;
    // Simulate a busy voice queue that has not started playing the wait
    // announcement yet when `screen.look` finishes and the answer arrives.
    voice.defer_cancellable();

    let turn_id = orchestrator.submit(ask("Regarde mon écran")).await.unwrap();
    until_ended(&mut events, &turn_id).await;
    voice.flush_cancellable();

    assert_eq!(spoken_texts(&voice), ["Je vois un mail."]);
}

#[tokio::test]
async fn a_tool_needing_confirmation_is_still_spoken_aloud_before_the_card() {
    let tools = FakeTools::new(&[("jarvis.test", "files.delete", returns("deleted"))]);
    let answers = vec![
        calls(&[("files.delete", "{}")]),
        says(&["Le fichier est supprimé."]),
    ];
    let policies = vec![policy_changes(
        "files.delete",
        "Supprimer a.txt",
        perm::DELETE_EFFECT,
    )];

    let (orchestrator, voice, gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator.submit(ask("Supprime a.txt")).await.unwrap();

    let plan = perm::next_card(&mut events).await;
    support::eventually(|| !voice.spoken().is_empty()).await;
    assert_eq!(
        spoken_texts(&voice),
        ["Je vais supprimer a.txt, je le fais ?"]
    );

    perm::decide(&gate, &plan, UserDecision::AllowOnce, Vec::new()).await;
    until_ended(&mut events, &turn_id).await;

    assert_eq!(
        spoken_texts(&voice),
        [
            "Je vais supprimer a.txt, je le fais ?",
            "Le fichier est supprimé."
        ]
    );
}

#[tokio::test]
async fn the_text_before_a_call_is_spoken_before_the_card() {
    let tools = FakeTools::new(&[("jarvis.test", "files.delete", returns("deleted"))]);
    let answers = vec![
        text_then_call(&["Je m'en charge."], "files.delete", "{}"),
        says(&["Le fichier est supprimé."]),
    ];
    let policies = vec![policy_changes(
        "files.delete",
        "Supprimer a.txt",
        perm::DELETE_EFFECT,
    )];

    let (orchestrator, voice, gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator.submit(ask("Supprime a.txt")).await.unwrap();

    let plan = perm::next_card(&mut events).await;
    support::eventually(|| voice.spoken().len() >= 2).await;
    assert_eq!(
        spoken_texts(&voice),
        ["Je m'en charge.", "Je vais supprimer a.txt, je le fais ?"]
    );

    perm::decide(&gate, &plan, UserDecision::AllowOnce, Vec::new()).await;
    until_ended(&mut events, &turn_id).await;
}

#[tokio::test(start_paused = true)]
async fn the_text_before_a_call_with_no_card_is_spoken_at_the_call() {
    let tools = FakeTools::new(&[(
        "jarvis.test",
        "notes.create",
        Behavior::Takes(
            Duration::from_secs(7),
            vec![jarvis_protocol::ToolContent::Text {
                text: "created".to_owned(),
            }],
        ),
    )]);
    let answers = vec![
        text_then_call(&["Je m'en charge."], "notes.create", "{}"),
        says(&["C'est prêt."]),
    ];
    let policies = vec![policy_changes(
        "notes.create",
        "Créer la note",
        perm::CHANGE_EFFECT,
    )];

    let (orchestrator, voice, _gate, mut events) = wire(answers, tools, policies).await;
    let turn_id = orchestrator.submit(ask("Crée une note")).await.unwrap();

    while !matches!(
        events.recv().await.unwrap().event,
        jarvis_protocol::Event::ToolCall { .. }
    ) {}
    assert_eq!(spoken_texts(&voice), ["Je m'en charge."]);
    wait_ended(&mut events, &turn_id).await;
}

#[tokio::test]
async fn the_text_before_a_stop_is_not_spoken() {
    let answers = vec![text_then_call(&["D'accord."], "turn.stop", "{}")];

    let (orchestrator, voice, _gate, mut events) =
        wire(answers, FakeTools::new(&[]), Vec::new()).await;
    let turn_id = orchestrator.submit(ask("Arrête de parler")).await.unwrap();
    until_ended(&mut events, &turn_id).await;

    assert_eq!(spoken_texts(&voice), Vec::<String>::new());
}

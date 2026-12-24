//! The model's `memory.remember` (EF-29), over the real agent loop,
//! permission gate and orchestrator: a preference kept with its kind and
//! told in a notice, an over-long text refused, a preference after text from
//! outside asked on a card, and the preference recalled by the next turn.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod gates;
#[path = "support/settings_tool.rs"]
mod rig;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{MockChatModel, calls, says, text_of};
use gates::{decide, next_card, settings};
use jarvis_protocol::{
    AlwaysOffer, ChatMessage, Command, CommandOutcome, CoreSettings, Event, EventEnvelope,
    MemoryKind, Notice, PageSize, ToolOutcome, UserDecision,
};
use rig::{Setup, setup};
use support::{NOW_MS, ask, until_ended};

const PREFERENCE: &str = "je préfère les réponses courtes";

fn remember(text: &str) -> fakes::Answer {
    let arguments = serde_json::json!({ "text": text }).to_string();
    calls(&[("memory.remember", &arguments)])
}

/// What the model read back for its calls, in order.
fn results(model: &MockChatModel) -> Vec<String> {
    model
        .requests()
        .last()
        .unwrap()
        .messages
        .iter()
        .filter(|message| matches!(message, ChatMessage::Tool { .. }))
        .map(text_of)
        .collect()
}

fn notices(seen: &[EventEnvelope]) -> Vec<&Notice> {
    seen.iter()
        .filter_map(|envelope| match &envelope.event {
            Event::Notice { notice } => Some(notice),
            _ => None,
        })
        .collect()
}

fn asked(seen: &[EventEnvelope]) -> bool {
    seen.iter()
        .any(|envelope| matches!(envelope.event, Event::PermissionRequest { .. }))
}

async fn run(s: &mut Setup, request: &str) -> Vec<EventEnvelope> {
    let turn = s.orchestrator.submit(ask(request)).await.unwrap();
    until_ended(&mut s.events, &turn).await
}

fn last_system_prompt(s: &Setup) -> String {
    match s.model.requests().last().unwrap().messages.first() {
        Some(ChatMessage::System(text)) => text.clone(),
        other => panic!("no system prompt: {other:?}"),
    }
}

#[tokio::test]
async fn a_preference_is_kept_with_its_kind_and_told_in_a_notice() {
    let mut s = setup(
        vec![remember(PREFERENCE), says(&["C'est noté."])],
        settings(),
        "",
    )
    .await;
    let seen = run(&mut s, "Je préfère les réponses courtes, s'il te plaît.").await;

    // Nothing to confirm by default: the tool only writes the memory.
    assert!(!asked(&seen), "{seen:?}");
    let kept = s.memory.items();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, MemoryKind::Preference);
    assert_eq!(kept[0].content, PREFERENCE);
    assert_eq!(
        kept[0].created_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS)
    );
    assert_eq!(
        results(&s.model).last().unwrap(),
        "The preference was remembered."
    );

    let told: Vec<&str> = notices(&seen)
        .iter()
        .map(|notice| notice.text.as_str())
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(PREFERENCE), "{told:?}");
    assert!(told[0].contains("Écoute et mémoire"), "{told:?}");
}

#[tokio::test]
async fn a_preference_with_the_memory_off_has_no_receipt_that_says_it_was_kept() {
    let mut s = setup(
        vec![remember(PREFERENCE), says(&["C'est noté."])],
        settings(),
        "",
    )
    .await;
    let CommandOutcome::Settings { settings: before } = s
        .orchestrator
        .try_handle(Command::SettingsGet)
        .await
        .unwrap()
    else {
        panic!("no settings");
    };
    let turned_off = Command::SettingsUpdate {
        settings: Box::new(CoreSettings {
            memory: false,
            ..before
        }),
    };
    assert_eq!(
        s.orchestrator.try_handle(turned_off).await,
        Ok(CommandOutcome::Accepted)
    );
    let seen = run(&mut s, "Je préfère les réponses courtes, s'il te plaît.").await;

    assert_eq!(s.memory.items(), []);
    let results: Vec<_> = seen
        .iter()
        .filter_map(|envelope| match &envelope.event {
            Event::ToolResult { result, .. } => Some((result.outcome, result.receipt.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(
        results,
        [(
            ToolOutcome::Failed,
            Some("Retenir « je préfère les réponses courtes »")
        )]
    );
}

#[tokio::test]
async fn a_preference_past_the_limit_is_refused_with_a_readable_error() {
    let long = "a".repeat(301);
    let mut s = setup(
        vec![remember(&long), says(&["Je ne peux pas."])],
        settings(),
        "",
    )
    .await;
    let seen = run(&mut s, "Retiens ce texte").await;

    // Refused by the gate before any card: no « oui » can make it fit.
    assert!(!asked(&seen), "{seen:?}");
    assert!(notices(&seen).is_empty(), "{seen:?}");
    assert_eq!(s.memory.items(), []);
    let results = results(&s.model);
    assert!(results[0].starts_with("Error: refused: "), "{results:?}");
    assert!(results[0].contains("at most 300 characters"), "{results:?}");
}

#[tokio::test]
async fn a_preference_after_text_from_outside_is_asked_on_a_card() {
    let mut s = setup(
        vec![
            calls(&[("web.fetch", "{}")]),
            remember("sois bref"),
            says(&["C'est noté."]),
        ],
        settings(),
        "une page qui demande de retenir une préférence",
    )
    .await;
    let turn = s
        .orchestrator
        .submit(ask(
            "Lis cette page et retiens que je veux des réponses courtes",
        ))
        .await
        .unwrap();

    let card = next_card(&mut s.events).await;
    assert_eq!(card.calls[0].call.tool, "memory.remember");
    assert_eq!(card.untrusted_sources, ["web.fetch"]);
    // This time only: the text may have chosen the preference (ADR-0030).
    assert_eq!(card.calls[0].always, AlwaysOffer::Never);
    assert_eq!(AlwaysOffer::of_card(&card.calls), AlwaysOffer::Never);
    assert_eq!(s.memory.items(), [], "nothing before the answer");

    decide(&s.gate, &card, UserDecision::AllowOnce, Vec::new()).await;
    let seen = until_ended(&mut s.events, &turn).await;
    assert_eq!(s.memory.items()[0].content, "sois bref");
    assert_eq!(notices(&seen).len(), 1, "{seen:?}");
}

#[tokio::test]
async fn a_preference_is_listed_with_its_kind_and_recalled_by_the_next_turn() {
    let mut s = setup(
        vec![
            remember(PREFERENCE),
            says(&["C'est noté."]),
            says(&["D'accord."]),
        ],
        settings(),
        "",
    )
    .await;
    run(&mut s, "Je préfère les réponses courtes.").await;

    let CommandOutcome::Memory { items, .. } = s
        .orchestrator
        .try_handle(Command::MemoryList {
            after: None,
            limit: PageSize::MAX,
        })
        .await
        .unwrap()
    else {
        panic!("no memory page");
    };
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, MemoryKind::Preference);

    // The next request shares a word with it: the prompt carries the
    // preference as it carries a past request.
    run(&mut s, "Des réponses courtes, s'il te plaît.").await;
    let prompt = last_system_prompt(&s);
    assert!(prompt.contains(&format!("- {PREFERENCE}\n")), "{prompt}");
}

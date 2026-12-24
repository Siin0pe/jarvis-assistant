use std::sync::Arc;

use jarvis_protocol::{PermissionReason, PlannedCall, PluginId, ToolCall};

use super::*;

fn plan() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: Vec::new(),
        announcement: "Je vais agir.".to_owned(),
        untrusted_sources: Vec::new(),
    }
}

/// Opens `plan`'s card for `turn_id` and returns what answers it.
fn opened(
    cards: &Arc<OpenCards>,
    bus: &EventBus,
    plan: &ToolPlan,
    turn_id: &TurnId,
) -> tokio::task::JoinHandle<Option<Answer>> {
    let cards = Arc::clone(cards);
    let bus = bus.clone();
    let plan = plan.clone();
    let turn_id = turn_id.clone();
    tokio::spawn(async move {
        cards
            .ask(&bus, &turn_id, &plan, Vec::new(), &CancellationToken::new())
            .await
    })
}

#[tokio::test]
async fn always_on_a_card_that_does_not_offer_it_counts_once() {
    let cards = Arc::new(OpenCards::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let plan = plan();
    let turn = TurnId::new("t1");
    let waiting = opened(&cards, &bus, &plan, &turn);
    while !matches!(
        events.recv().await.unwrap().event,
        Event::PermissionRequest { .. }
    ) {}
    assert_eq!(cards.pending().len(), 1);

    cards
        .decide(&plan.id, UserDecision::AlwaysAllow, Vec::new())
        .unwrap();
    let answer = waiting.await.unwrap().unwrap();
    assert_eq!(answer.decision, UserDecision::AllowOnce);
    assert_eq!(
        cards.pending(),
        [] as [PermissionRequest; 0],
        "the card is closed"
    );
}

#[tokio::test]
async fn a_mistyped_call_id_leaves_the_card_open() {
    let cards = Arc::new(OpenCards::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let plan = plan();
    let turn = TurnId::new("t1");
    let waiting = opened(&cards, &bus, &plan, &turn);
    while !matches!(
        events.recv().await.unwrap().event,
        Event::PermissionRequest { .. }
    ) {}

    let unknown = ToolCallId::new("t1.9");
    assert_eq!(
        cards.decide(&plan.id, UserDecision::AllowOnce, vec![unknown.clone()]),
        Err(CommandError::UnknownToolCall { call_id: unknown })
    );
    assert_eq!(cards.pending().len(), 1, "still open for a right answer");

    cards
        .decide(&plan.id, UserDecision::Deny, Vec::new())
        .unwrap();
    assert_eq!(waiting.await.unwrap().unwrap().decision, UserDecision::Deny);
}

#[tokio::test]
async fn words_that_name_a_step_answer_only_a_card_that_asks_just_it() {
    use PermissionReason::{DeleteData, DeleteFile, DeleteFolder, ProtectedFolder, SendMail};
    use SpokenAnswer::{AnotherStep, Decided};

    let cancel = "Annuler un rappel : « Prendre une douche »";
    let mail = "Envoyer « Bonjour » à Paul";
    for (steps, verb, answer) in [
        (
            vec![(DeleteFolder, "Supprimer a")],
            StepVerb::Delete,
            Decided,
        ),
        (
            vec![(DeleteFile, "Supprimer a"), (DeleteData, cancel)],
            StepVerb::Delete,
            Decided,
        ),
        (
            vec![(ProtectedFolder, "Supprimer a")],
            StepVerb::Delete,
            Decided,
        ),
        (vec![(DeleteData, cancel)], StepVerb::Cancel, Decided),
        (
            vec![(DeleteData, "Cancel a reminder")],
            StepVerb::Cancel,
            Decided,
        ),
        (vec![(SendMail, mail)], StepVerb::Send, Decided),
        (vec![(SendMail, mail)], StepVerb::Delete, AnotherStep),
        // « oui, annule » to a mail: maybe a refusal, never a sending.
        (vec![(SendMail, mail)], StepVerb::Cancel, AnotherStep),
        // A mail among the deletions: these words do not cover it.
        (
            vec![(DeleteFolder, "Supprimer a"), (SendMail, mail)],
            StepVerb::Delete,
            AnotherStep,
        ),
    ] {
        let turn = TurnId::new("t1");
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let mut plan = plan();
        plan.calls = steps
            .iter()
            .map(|(reason, question)| PlannedCall {
                summary: (*question).to_owned(),
                ..asked(*reason)
            })
            .collect();
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}
        assert_eq!(cards.confirm_step(&turn, verb, &[]), answer, "{steps:?}");
        if answer == AnotherStep {
            assert_eq!(cards.pending().len(), 1, "still open");
            cards.decide_spoken(&turn, UserDecision::Deny, &[]);
        }
        waiting.await.unwrap().unwrap();
    }
}

/// A step the card asks for, for `reason`.
fn asked(reason: PermissionReason) -> PlannedCall {
    PlannedCall {
        call: ToolCall {
            id: ToolCallId::new("t1.1"),
            plugin_id: PluginId::new("jarvis.writing"),
            tool: "writing.replace_selection".to_owned(),
            arguments: serde_json::json!({ "original": "hello world", "text": "Bonjour" }),
            decision: None,
            summary: None,
            label: None,
        },
        summary: "Remplacer « hello world » par « Bonjour »".to_owned(),
        read_only: false,
        reason: Some(reason),
        needs_validation: true,
        value: None,
        folder: None,
        always: AlwaysOffer::Never,
    }
}

/// A card after text from outside, for a step that stays on the
/// computer and is said in one sentence: it takes a spoken « oui ».
fn local_after_untrusted() -> ToolPlan {
    let call = asked(PermissionReason::EditDocument);
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![call],
        announcement: "Je vais remplacer « hello world » par « Bonjour », d'accord ?".to_owned(),
        untrusted_sources: vec!["writing.get_selection".to_owned()],
    }
}

/// Opens `plan`'s card for turn `t1`, waits for it, answers it by voice
/// with `decision` and the `heard` plans, and returns what that did and
/// the answer the turn got, if any.
async fn spoken(
    plan: ToolPlan,
    decision: UserDecision,
    heard: &[PlanId],
) -> (SpokenAnswer, Option<UserDecision>) {
    let cards = Arc::new(OpenCards::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let turn = TurnId::new("t1");
    let waiting = opened(&cards, &bus, &plan, &turn);
    while !matches!(
        events.recv().await.unwrap().event,
        Event::PermissionRequest { .. }
    ) {}
    let said = cards.decide_spoken(&turn, decision, heard);
    if said == SpokenAnswer::Decided {
        return (said, waiting.await.unwrap().map(|answer| answer.decision));
    }
    waiting.abort();
    (said, None)
}

#[tokio::test]
async fn a_spoken_yes_after_untrusted_text_answers_the_step_the_user_heard() {
    let plan = local_after_untrusted();
    let heard = [plan.id.clone()];
    assert_eq!(
        spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
        (SpokenAnswer::Decided, Some(UserDecision::AllowOnce))
    );
    // Not heard (the voice is off, or cut): the screen answers.
    assert_eq!(
        spoken(plan.clone(), UserDecision::AllowOnce, &[]).await,
        (SpokenAnswer::OnScreenOnly, None)
    );
    // « Non » is always taken.
    assert_eq!(
        spoken(plan, UserDecision::Deny, &[]).await,
        (SpokenAnswer::Decided, Some(UserDecision::Deny))
    );
}

#[tokio::test]
async fn a_spoken_yes_never_sends_something_out_after_untrusted_text() {
    let mut plan = local_after_untrusted();
    plan.calls[0].reason = Some(PermissionReason::SendMail);
    let heard = [plan.id.clone()];
    assert_eq!(
        spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
        (SpokenAnswer::OnScreenOnly, None)
    );
    assert_eq!(
        spoken(plan, UserDecision::Deny, &heard).await,
        (SpokenAnswer::Decided, Some(UserDecision::Deny))
    );
}

#[tokio::test]
async fn a_spoken_yes_answers_a_card_without_untrusted_text_heard_or_not() {
    let mut plan = local_after_untrusted();
    plan.untrusted_sources.clear();
    plan.calls[0].reason = Some(PermissionReason::SendMail);
    assert_eq!(
        spoken(plan.clone(), UserDecision::AllowOnce, &[]).await,
        (SpokenAnswer::Decided, Some(UserDecision::AllowOnce))
    );
    assert_eq!(
        spoken(plan, UserDecision::Deny, &[]).await,
        (SpokenAnswer::Decided, Some(UserDecision::Deny))
    );
}

#[test]
fn a_card_nobody_opened_is_unknown_and_pending_is_empty() {
    let cards = OpenCards::default();
    assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
    assert_eq!(
        cards.decide(&PlanId::new("p1"), UserDecision::AllowOnce, Vec::new()),
        Err(CommandError::UnknownPlan {
            plan_id: PlanId::new("p1")
        })
    );
    assert_eq!(
        cards.decide_spoken(&TurnId::new("t1"), UserDecision::Deny, &[]),
        SpokenAnswer::NoCard
    );
}

#[tokio::test]
async fn a_card_that_adds_a_connection_takes_only_a_no_by_voice() {
    use jarvis_protocol::{CORE_PLUGIN, Decision, PlannedCall, PluginId, ToolCall};

    let cards = Arc::new(OpenCards::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let mut plan = plan();
    plan.calls.push(PlannedCall {
        call: ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: "connections.add".to_owned(),
            arguments: serde_json::json!({ "url": "https://mcp.example.com/mcp" }),
            decision: Some(Decision::Ask),
            summary: None,
            label: None,
        },
        summary: "Ajouter la connexion mcp.example.com".to_owned(),
        read_only: false,
        reason: None,
        needs_validation: true,
        value: None,
        folder: None,
        always: AlwaysOffer::Never,
    });
    let turn = TurnId::new("t1");
    let waiting = opened(&cards, &bus, &plan, &turn);
    while !matches!(
        events.recv().await.unwrap().event,
        Event::PermissionRequest { .. }
    ) {}

    assert_eq!(
        cards.decide_spoken(
            &turn,
            UserDecision::AllowOnce,
            std::slice::from_ref(&plan.id)
        ),
        SpokenAnswer::OnScreenOnly
    );
    assert_eq!(cards.pending().len(), 1, "still open for a click");
    assert_eq!(
        cards.decide_spoken(&turn, UserDecision::Deny, &[]),
        SpokenAnswer::Decided
    );
    assert_eq!(waiting.await.unwrap().unwrap().decision, UserDecision::Deny);
}

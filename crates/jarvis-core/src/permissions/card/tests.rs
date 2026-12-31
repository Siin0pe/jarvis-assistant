use std::sync::Arc;

use jarvis_protocol::{PlannedCall, PluginId, ToolAsk, ToolCall, ToolEffect};

use super::{
    AlwaysOffer, Answer, CancellationToken, CommandError, Event, EventBus, OpenCards,
    PermissionRequest, PlanId, SpokenAnswer, StepVerb, ToolCallId, ToolPlan, TurnId, UserDecision,
};

const DELETE: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: false,
    ask: ToolAsk::Default,
};

const EDIT: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Default,
};

const SEND: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: true,
    ask: ToolAsk::EachTime,
};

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
            .ask(
                &bus,
                &turn_id,
                &plan,
                Vec::new(),
                None,
                &CancellationToken::new(),
            )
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
    use SpokenAnswer::{AnotherStep, Decided};

    let cancel = "Annuler un rappel : « Prendre une douche »";
    let mail = "Envoyer « Bonjour » à Paul";
    let close = "Fermer une fenêtre : « Word: Rapport »";
    for (steps, verb, answer) in [
        (vec![(DELETE, "Supprimer a")], StepVerb::Delete, Decided),
        (
            vec![(DELETE, "Supprimer a"), (DELETE, cancel)],
            StepVerb::Delete,
            Decided,
        ),
        (vec![(DELETE, cancel)], StepVerb::Cancel, Decided),
        (
            vec![(DELETE, "Cancel a reminder")],
            StepVerb::Cancel,
            Decided,
        ),
        (vec![(SEND, mail)], StepVerb::Send, Decided),
        (vec![(EDIT, close)], StepVerb::Close, Decided),
        (vec![(EDIT, close)], StepVerb::Delete, AnotherStep),
        (vec![(SEND, mail)], StepVerb::Delete, AnotherStep),
        // « oui, annule » to a mail: maybe a refusal, never a sending.
        (vec![(SEND, mail)], StepVerb::Cancel, AnotherStep),
        // A mail among the deletions: these words do not cover it.
        (
            vec![(DELETE, "Supprimer a"), (SEND, mail)],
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
            .map(|(effect, question)| PlannedCall {
                summary: (*question).to_owned(),
                ..asked(*effect)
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

/// A step the card asks for, with `effect`.
fn asked(effect: ToolEffect) -> PlannedCall {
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
        reason: None,
        effect,
        needs_validation: true,
        value: None,
        folder: None,
        always: AlwaysOffer::Never,
        connection: None,
    }
}

/// A card after text from outside, for a step that stays on the
/// computer and is said in one sentence: it takes a spoken « oui ».
fn local_after_untrusted() -> ToolPlan {
    let call = asked(EDIT);
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![call],
        announcement: "Je vais remplacer « hello world » par « Bonjour », je le fais ?".to_owned(),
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

/// Jarvis names the task and never says the steps: a « oui » by voice would
/// keep what the user never heard.
#[tokio::test]
async fn a_spoken_yes_never_teaches_a_procedure() {
    let mut plan = local_after_untrusted();
    plan.untrusted_sources.clear();
    "memory.remember".clone_into(&mut plan.calls[0].call.tool);
    plan.calls[0].call.plugin_id = PluginId::new(jarvis_protocol::CORE_PLUGIN);
    plan.calls[0].call.arguments = serde_json::json!({ "task": "fiche", "text": "Fais un plan." });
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
async fn a_spoken_yes_never_sends_something_out_after_untrusted_text() {
    let mut plan = local_after_untrusted();
    plan.calls[0].effect = SEND;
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
    plan.calls[0].effect = SEND;
    assert_eq!(
        spoken(plan.clone(), UserDecision::AllowOnce, &[]).await,
        (SpokenAnswer::Decided, Some(UserDecision::AllowOnce))
    );
    assert_eq!(
        spoken(plan, UserDecision::Deny, &[]).await,
        (SpokenAnswer::Decided, Some(UserDecision::Deny))
    );
}

/// A spoken « oui » to a card announced as `announcement` is refused, with
/// and without text from outside, even heard; a « non » is taken.
async fn assert_only_a_no_by_voice(announcement: &str) {
    for untrusted in [true, false] {
        let mut plan = local_after_untrusted();
        plan.announcement = announcement.to_owned();
        if !untrusted {
            plan.untrusted_sources.clear();
        }
        let heard = [plan.id.clone()];
        assert_eq!(
            spoken(plan.clone(), UserDecision::AllowOnce, &heard).await,
            (SpokenAnswer::OnScreenOnly, None),
            "{announcement} (untrusted: {untrusted})"
        );
        assert_eq!(
            spoken(plan, UserDecision::Deny, &heard).await,
            (SpokenAnswer::Decided, Some(UserDecision::Deny)),
            "{announcement} (untrusted: {untrusted})"
        );
    }
}

#[tokio::test]
async fn a_spoken_yes_never_accepts_a_value_holding_html() {
    assert_only_a_no_by_voice(
        "Je vais remplacer « a » par « b <span title=\"c\">d</span> », je le fais ?",
    )
    .await;
}

#[tokio::test]
async fn a_spoken_yes_never_accepts_a_value_holding_an_image() {
    assert_only_a_no_by_voice("Je vais remplacer « a » par « b ![c](d.png) », je le fais ?").await;
}

#[tokio::test]
async fn a_spoken_yes_never_accepts_a_value_holding_an_address() {
    for address in [
        "<https://example.com/a>",
        "https://example.com/a",
        "[b](https://example.com/a)",
    ] {
        assert_only_a_no_by_voice(&format!(
            "Je vais remplacer « a » par « {address} », je le fais ?"
        ))
        .await;
    }
}

#[tokio::test]
async fn a_spoken_yes_never_accepts_a_question_the_voice_would_not_say() {
    assert_only_a_no_by_voice("Je vais remplacer « a » par « ui.show », je le fais ?").await;
}

#[tokio::test]
async fn an_announcement_in_plain_words_takes_a_spoken_yes() {
    for untrusted in [true, false] {
        let mut plan = local_after_untrusted();
        if !untrusted {
            plan.untrusted_sources.clear();
        }
        let heard = [plan.id.clone()];
        assert_eq!(
            spoken(plan, UserDecision::AllowOnce, &heard).await,
            (SpokenAnswer::Decided, Some(UserDecision::AllowOnce)),
            "untrusted: {untrusted}"
        );
    }
}

#[tokio::test]
async fn a_step_confirmed_by_its_verb_needs_the_whole_announcement_too() {
    for (announcement, answer) in [
        (
            "Je vais supprimer *.txt, je le fais ?",
            SpokenAnswer::OnScreenOnly,
        ),
        (
            "Je vais supprimer a.txt, je le fais ?",
            SpokenAnswer::Decided,
        ),
    ] {
        let turn = TurnId::new("t1");
        let cards = Arc::new(OpenCards::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let mut plan = plan();
        plan.calls = vec![asked(DELETE)];
        plan.announcement = announcement.to_owned();
        let waiting = opened(&cards, &bus, &plan, &turn);
        while !matches!(
            events.recv().await.unwrap().event,
            Event::PermissionRequest { .. }
        ) {}
        let heard = [plan.id.clone()];
        assert_eq!(cards.confirm_step(&turn, StepVerb::Delete, &heard), answer);
        if answer == SpokenAnswer::OnScreenOnly {
            assert_eq!(cards.pending().len(), 1, "still open");
            cards.decide_spoken(&turn, UserDecision::Deny, &[]);
        }
        waiting.await.unwrap().unwrap();
    }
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
        effect: ToolEffect {
            changes: true,
            reversible: true,
            leaves: true,
            ask: ToolAsk::Never,
        },
        needs_validation: true,
        value: None,
        folder: None,
        always: AlwaysOffer::Never,
        connection: None,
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

#[tokio::test]
async fn a_cancelled_turn_opens_no_late_card() {
    let cards = Arc::new(OpenCards::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let cancel = CancellationToken::new();
    cancel.cancel();

    let answer = cards
        .ask(&bus, &TurnId::new("t1"), &plan(), Vec::new(), None, &cancel)
        .await;
    assert!(answer.is_none());
    assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
    assert!(events.try_recv().is_err(), "no PermissionRequest published");
}

#[tokio::test]
async fn closing_a_turn_drops_its_open_card() {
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

    cards.close_turn(&turn);
    assert_eq!(cards.pending(), [] as [PermissionRequest; 0]);
    assert_eq!(
        cards.decide_spoken(
            &turn,
            UserDecision::AllowOnce,
            std::slice::from_ref(&plan.id)
        ),
        SpokenAnswer::NoCard
    );
    assert_eq!(
        cards.decide(&plan.id, UserDecision::AllowOnce, Vec::new()),
        Err(CommandError::UnknownPlan { plan_id: plan.id })
    );
    assert!(waiting.await.unwrap().is_none());
}

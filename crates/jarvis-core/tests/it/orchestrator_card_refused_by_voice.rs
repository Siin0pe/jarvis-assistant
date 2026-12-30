//! Refusing a card aloud, and the words that decide nothing (ADR-0157,
//! ADR-0197).

use crate::support::asked;
use crate::support::orchestrator as support;
use crate::support::time;

use asked::{Asked, ended, plan, said_at, said_earlier};
use jarvis_protocol::{Command, CommandOutcome, Event, Lang, PermissionRequest, VoiceEvent};
use support::said;
use time::after;

#[tokio::test(start_paused = true)]
async fn an_exact_no_closes_the_card_however_late() {
    for words in ["Non.", "Non !", "Euh, non.", "No."] {
        for late in [0, 50_000] {
            let mut s = Asked::start(true).await;
            s.sounds(500).await;
            s.is_silent().await;
            after(late).await;
            s.hears(said(words, Lang::Fr)).await;
            s.refused(words);
            let turn_id = s.turn_id.clone();
            assert!(!ended(&s.seen(), &turn_id), "{words}: the turn answers");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn thanks_over_a_card_leaves_it_open_and_heard() {
    for words in ["Merci.", "Laisse tomber."] {
        let s = Asked::start(true).await;
        s.sounds(500).await;
        s.is_silent().await;
        s.hears(said(words, Lang::Fr)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        s.hears(said("Oui.", Lang::Fr)).await;
        s.accepted();
    }
}

#[tokio::test(start_paused = true)]
async fn a_request_over_a_card_closes_it_and_reads_what_it_asked() {
    for words in [
        "Oui, supprime-le.",
        "Euh, oui, annule.",
        "Annule.",
        "Annule-le.",
        "D'accord.",
        "Ok.",
        "Vas-y.",
        "Ouais.",
        "Supprime-le.",
        "Non merci.",
        "Non, annule.",
        "Oui, d'accord.",
        "All right.",
        "Oui mais change l'heure.",
        "Yes but change it.",
        "Non, ne le lance pas.",
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.is_silent().await;
        s.hears(said(words, Lang::Fr)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        assert!(ended(&s.seen(), &turn_id), "{words}: the model reads it");
        let extra = s.engine.extra_context().join("\n");
        assert!(
            extra.contains(r#"files.delete {"path":"notes.txt"}"#),
            "{words}: {extra}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_card_left_gives_no_long_arguments_nor_an_address() {
    for arguments in [
        serde_json::json!({ "path": "a".repeat(2_000) }),
        serde_json::json!({ "body": "write to support@example.com" }),
    ] {
        let mut plan = plan();
        plan.calls[0].call.arguments = arguments;
        let s = Asked::start(true).await;
        *s.cards.pending.lock() = vec![PermissionRequest::new(plan)];
        s.sounds(500).await;
        s.is_silent().await;
        s.hears(said("Oui mais change l'heure.", Lang::Fr)).await;
        let extra = s.engine.extra_context().join("\n");
        assert!(
            extra.ends_with("\n- files.delete (arguments not shown: never guess them)"),
            "{extra}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_card_that_follows_text_from_outside_is_not_given() {
    let mut plan = plan();
    plan.untrusted_sources = vec!["files.read".into()];
    let s = Asked::start(true).await;
    *s.cards.pending.lock() = vec![PermissionRequest::new(plan)];
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui mais change l'heure.", Lang::Fr)).await;
    assert_eq!(s.engine.extra_context(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_change_said_in_two_parts_still_reads_the_card() {
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui mais change l'heure", Lang::Fr)).await;
    s.hears(said_at("à dix-huit heures.", 1_000)).await;
    let seen = s.seen();
    let started = seen
        .iter()
        .filter(|envelope| matches!(envelope.event, Event::TurnStarted { .. }))
        .count();
    assert_eq!(started, 2, "the second part replaces the first: {seen:?}");
    let extra = s.engine.extra_context().join("\n");
    assert!(extra.contains("files.delete"), "{extra}");
}

#[tokio::test(start_paused = true)]
async fn a_change_taken_back_still_reads_the_card() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui mais change l'heure", Lang::Fr)).await;
    s.hears(said_at("Non, plutôt à dix-neuf heures.", 1_000))
        .await;
    let history = s.engine.history();
    assert!(
        history.iter().any(|request| request.contains("l'heure")),
        "taken back, not joined: {history:?}"
    );
    let extra = s.engine.extra_context().join("\n");
    assert!(extra.contains("files.delete"), "{extra}");
}

#[tokio::test(start_paused = true)]
async fn a_request_finished_as_its_card_asked_reads_none() {
    let mut s = Asked::start(true).await;
    s.hears(said_earlier("et le brouillon aussi.")).await;
    let turn_id = s.turn_id.clone();
    assert!(ended(&s.seen(), &turn_id), "joined to the request");
    assert_eq!(s.engine.extra_context(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_request_with_no_card_open_reads_none() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.cards.pending.lock().clear();
    s.hears(said("Oui mais change l'heure.", Lang::Fr)).await;
    assert_eq!(s.engine.extra_context(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_typed_phrase_other_than_yes_or_no_opens_a_request_and_closes_the_card() {
    let mut s = Asked::start(false).await;
    let typed = Command::typed("laisse tomber".into());
    let outcome = s.orchestrator.try_handle(typed).await;
    assert!(
        matches!(outcome, Ok(CommandOutcome::TurnStarted { .. })),
        "{outcome:?}"
    );
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(ended(&s.seen(), &turn_id), "the model reads it");
    let extra = s.engine.extra_context().join("\n");
    assert!(
        extra.contains(r#"files.delete {"path":"notes.txt"}"#),
        "{extra}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_yes_over_his_voice_decides_nothing() {
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.clock.advance(1_000);
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(said_at("Oui.", 999)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id), "the card waits");
    s.hears(said_at("Oui.", 3_500)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn words_a_card_answered_on_screen_does_not_take_say_so() {
    for (words, over) in [("Oui.", true), ("Oui.", false)] {
        let mut s = Asked::start(true).await;
        // Its question is not said whole (ADR-0156).
        s.cards.pending.lock()[0].spoken_yes = false;
        s.sounds(500).await;
        if !over {
            s.is_silent().await;
        }
        s.hears(said(words, Lang::Fr)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let seen = s.seen();
        let notices: Vec<&str> = seen
            .iter()
            .filter_map(|envelope| match &envelope.event {
                Event::Notice { notice } => Some(notice.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(notices, ["Confirme celle-là à l'écran."], "{words}");
        // The card still takes a « non ».
        s.hears(said("Non.", Lang::Fr)).await;
        s.refused(words);
    }
}

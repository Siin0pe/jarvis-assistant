//! Refusing a card aloud, and the words that decide nothing (ADR-0157).

use crate::support::asked;
use crate::support::orchestrator as support;
use crate::support::time;

use asked::{Asked, ended, plan, said_at, said_earlier};
use jarvis_protocol::{
    Command, CommandOutcome, Event, Lang, PermissionRequest, ToolPlan, VoiceEvent,
};
use support::said;
use time::after;

#[tokio::test(start_paused = true)]
async fn a_short_refusal_closes_the_card_however_late() {
    for words in [
        "Annule.",
        "Non, laisse.",
        "Ouais non laisse.",
        "Oui mais non.",
        "Laisse tomber.",
        "Never mind.",
        "Non, ne le supprime pas.",
    ] {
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
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Merci.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
}

/// The step of « Annuler un rappel ? ».
fn cancels_a_reminder() -> ToolPlan {
    let mut plan = plan();
    plan.calls[0].summary = "Annuler le rappel « pain »".into();
    plan.calls[0].reason = None;
    plan
}

#[tokio::test(start_paused = true)]
async fn cancel_alone_decides_nothing_on_a_card_that_cancels() {
    let mut s = Asked::start(true).await;
    *s.cards.pending.lock() = vec![PermissionRequest::new(cancels_a_reminder())];
    s.hears(said("Annule.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    let seen = s.seen();
    assert!(!ended(&seen, &turn_id));
    assert!(
        seen.iter()
            .any(|envelope| matches!(&envelope.event, Event::Notice { notice } if notice.text.contains("pas compris"))),
        "{seen:?}"
    );
    s.hears(said("Euh, oui, annule.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_request_over_a_card_closes_it_and_reads_what_it_asked() {
    for (words, typed) in [
        ("Oui mais change l'heure.", false),
        ("Yes but change it.", false),
        ("Non, ne le lance pas.", false),
        ("oui mais change l'heure", true),
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.is_silent().await;
        if typed {
            let outcome = s
                .orchestrator
                .try_handle(Command::typed(words.into()))
                .await;
            assert!(outcome.is_ok(), "{words}: {outcome:?}");
            after(0).await;
        } else {
            s.hears(said(words, Lang::Fr)).await;
        }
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
async fn a_refusal_typed_closes_the_card_too() {
    let s = Asked::start(false).await;
    let typed = Command::typed("laisse tomber".into());
    assert_eq!(
        s.orchestrator.try_handle(typed).await,
        Ok(CommandOutcome::Accepted)
    );
    s.refused("laisse tomber");
}

#[tokio::test(start_paused = true)]
async fn an_agreement_with_a_reserve_or_over_his_voice_decides_nothing() {
    // What the microphone may keep of Jarvis's own question.
    for (words, over) in [
        ("Supprime.", true),
        ("Supprime le…", true),
        ("Supprime-le.", true),
        ("D'accord.", true),
        ("Ok.", true),
        ("D'accord, attends.", false),
        ("Ok Jarvis.", false),
        ("Attends, supprime-le.", false),
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.clock.advance(1_000);
        if over {
            s.hears(VoiceEvent::BargeIn).await;
        } else {
            s.is_silent().await;
        }
        s.hears(said_at(words, if over { 999 } else { 3_000 }))
            .await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "{words}: the card waits");
        s.hears(said_at("Oui, supprime-le.", 3_500)).await;
        s.accepted();
    }
}

#[tokio::test(start_paused = true)]
async fn words_a_card_answered_on_screen_does_not_take_say_so() {
    for (words, over) in [
        ("Oui.", true),
        ("D'accord.", false),
        ("Supprime-le.", false),
    ] {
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

//! The card of a change the model asks for (JAR-214): the setting's name,
//! the new value and the one before with their unit, in the turn's language.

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
mod settings_support;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::says;
use gates::{decide, next_card, settings};
use jarvis_protocol::{AlwaysOffer, Command, Lang, ToolPlan, UserDecision, ValidationMode};
use settings_support::{set, setup};
use support::ask;

/// The card `settings.set` of `key` to `value` opens, for a turn in `lang`.
async fn card(lang: Lang, mode: ValidationMode, key: &str, value: &str) -> ToolPlan {
    let mut s = setup(vec![set(key, value), says(&["Non."])], settings(mode), "").await;
    let mut wanted = s.orchestrator.settings();
    wanted.language = lang;
    s.orchestrator
        .try_handle(Command::SettingsUpdate {
            settings: Box::new(wanted),
        })
        .await
        .unwrap();
    s.orchestrator.submit(ask("Écoute plus longtemps")).await;
    let card = next_card(&mut s.events).await;
    decide(&s.gate, &card, UserDecision::Deny, Vec::new()).await;
    card
}

#[tokio::test]
async fn a_french_card_names_the_setting_and_both_values_in_seconds() {
    let plan = card(Lang::Fr, ValidationMode::Sensitive, "followUpMs", "200000").await;
    let asked = "Changer un réglage, écoute après une réponse : 200 s (avant : 20 s)";
    assert_eq!(plan.calls[0].summary, asked);
    assert_eq!(plan.calls[0].call.summary.as_deref(), Some(asked));
    assert_eq!(
        plan.announcement,
        "Je vais changer un réglage, écoute après une réponse : 200 s (avant : 20 s)."
    );
    // Not the internal key, which the card showed under the sentence.
    assert_eq!(plan.calls[0].value, None);
}

#[tokio::test]
async fn an_english_turn_gets_an_english_card() {
    let plan = card(
        Lang::En,
        ValidationMode::Sensitive,
        "echoCancellation",
        "false",
    )
    .await;
    assert_eq!(
        plan.calls[0].summary,
        "Change a setting, echo cancellation: off (before: on)"
    );
    assert_eq!(
        plan.announcement,
        "I will change a setting, echo cancellation: off (before: on)."
    );
}

#[tokio::test]
async fn a_card_that_offers_always_shows_the_setting_it_would_keep() {
    // `actions` asks for a direct setting too, with « always » for this one.
    let plan = card(Lang::Fr, ValidationMode::Actions, "theme", "\"light\"").await;
    assert_eq!(plan.calls[0].always, AlwaysOffer::Value);
    assert_eq!(plan.calls[0].value.as_deref(), Some("thème"));
    assert_eq!(
        plan.calls[0].summary,
        "Changer un réglage, thème : clair (avant : sombre)"
    );
}

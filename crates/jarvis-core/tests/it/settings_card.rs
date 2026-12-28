//! The card of a change the model asks for: the setting's name,
//! the new value and the one before with their unit, in the turn's language.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::permissions as gates;
use crate::support::settings_tool as settings_support;

use fakes::says;
use gates::{asking, decide, next_card, settings};
use jarvis_protocol::{AlwaysOffer, Command, Lang, PermissionSettings, ToolPlan, UserDecision};
use settings_support::{set, setup};
use support::ask;

/// The card `settings.set` of `key` to `value` opens, for a turn in `lang`,
/// under `permissions`.
async fn card(lang: Lang, permissions: PermissionSettings, key: &str, value: &str) -> ToolPlan {
    let mut s = setup(vec![set(key, value), says(&["Non."])], permissions, "").await;
    let mut wanted = s.orchestrator.settings();
    wanted.language = lang;
    s.orchestrator
        .try_handle(Command::SettingsUpdate {
            settings: Box::new(wanted),
        })
        .await
        .unwrap();
    s.orchestrator
        .submit(ask("Écoute plus longtemps"))
        .await
        .unwrap();
    let card = next_card(&mut s.events).await;
    decide(&s.gate, &card, UserDecision::Deny, Vec::new()).await;
    card
}

#[tokio::test]
async fn a_french_card_names_the_setting_and_both_values_in_seconds() {
    let plan = card(Lang::Fr, settings(), "followUpMs", "200000").await;
    let asked = "Changer un réglage, écoute après une réponse : 200 s (avant : 20 s)";
    assert_eq!(plan.calls[0].summary, asked);
    assert_eq!(plan.calls[0].call.summary.as_deref(), Some(asked));
    assert_eq!(
        plan.announcement,
        "Je vais passer le réglage écoute après une réponse à 200 secondes, je le fais ?"
    );
    // Not the internal key, which the card showed under the sentence.
    assert_eq!(plan.calls[0].value, None);
}

#[tokio::test]
async fn an_english_turn_gets_an_english_card() {
    let plan = card(Lang::En, settings(), "echoCancellation", "false").await;
    assert_eq!(
        plan.calls[0].summary,
        "Change a setting, echo cancellation: off (before: on)"
    );
    assert_eq!(
        plan.announcement,
        "I will set the echo cancellation to off, shall I?"
    );
}

#[tokio::test]
async fn a_setting_the_user_asks_about_is_named_in_its_sentence_and_offers_no_always() {
    // « Demander » asks for a direct setting too: the user changes that
    // choice in « Fonctions », not on the card.
    let plan = card(Lang::Fr, asking(&["settings.set"]), "theme", "\"light\"").await;
    assert_eq!(plan.calls[0].always, AlwaysOffer::Never);
    assert_eq!(plan.calls[0].value, None);
    assert_eq!(
        plan.calls[0].summary,
        "Changer un réglage, thème : clair (avant : sombre)"
    );
}

#[tokio::test]
async fn a_display_mode_card_words_the_mode_in_both_languages() {
    for (lang, summary, announcement) in [
        (
            Lang::Fr,
            "Changer un réglage, mode d'affichage : plein écran fenêtré (avant : plein écran)",
            "Je vais passer le réglage mode d'affichage à plein écran fenêtré, je le fais ?",
        ),
        (
            Lang::En,
            "Change a setting, display mode: borderless window (before: full screen)",
            "I will set the display mode to borderless window, shall I?",
        ),
    ] {
        let plan = card(
            lang,
            asking(&["settings.set"]),
            "displayMode",
            "\"borderless\"",
        )
        .await;
        assert_eq!(plan.calls[0].summary, summary);
        assert_eq!(plan.calls[0].call.summary.as_deref(), Some(summary));
        assert_eq!(plan.announcement, announcement);
    }
}

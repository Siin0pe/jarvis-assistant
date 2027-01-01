//! Scripted requests that open HUD views: « Jarvis, ouvre les réglages du
//! modèle », then the history, the orb and full screen again.

use crate::event::{Event, EventEnvelope, HudView};
use crate::ids::{PluginId, ToolCallId};
use crate::permission::Decision;
use crate::plugin::CORE_PLUGIN;
use crate::tool::{ToolCall, ToolOutcome, ToolResult};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::Lang;

use super::script::{Script, text};

/// One spoken request per view, each answered by the core tool `ui.show`:
/// the orchestrator publishes `tool.call`, then `ui.show` (`orchestrator/
/// turn.rs`), then the loop's result and the short answer.
#[must_use]
pub fn navigation() -> Vec<EventEnvelope> {
    let requests = [
        (
            "Jarvis, ouvre les réglages du modèle",
            HudView::Settings {
                page: Some("model".into()),
            },
            "Voici les réglages du modèle.",
        ),
        (
            "Jarvis, montre l'historique",
            HudView::History,
            "Voici tes conversations.",
        ),
        ("Jarvis, réduis-toi", HudView::Orb, "D'accord."),
        ("Jarvis, plein écran", HudView::Fullscreen, "Me voilà."),
    ];
    let mut script = Script::new(None);
    for (n, (said, view, answer)) in requests.into_iter().enumerate() {
        script = request(script, n + 1, said, view, answer);
    }
    script.done()
}

/// Appends one request, its `ui.show` call, the view and the answer, two
/// seconds after the previous one. The call's arguments are the view as
/// it serializes (`{ "view": …, "page": … }`), which `ui.show`
/// reads.
fn request(script: Script, n: usize, said: &str, view: HudView, answer: &str) -> Script {
    // A `HudView` always serializes (strings and a tag); `Null` never shows.
    let arguments = serde_json::to_value(&view).unwrap_or_default();
    let call_id = ToolCallId::new(format!("call-ui-{n}"));
    script
        .turn(&format!("turn-ui-{n}"))
        .after(
            2_000,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: said.into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(
            600,
            Event::ToolCall {
                call: ToolCall {
                    id: call_id.clone(),
                    plugin_id: PluginId::new(CORE_PLUGIN),
                    tool: "ui.show".into(),
                    arguments,
                    decision: Some(Decision::Allow),
                    summary: None,
                    label: None,
                },
            },
        )
        .after(0, Event::UiShow { view })
        .after(
            5,
            Event::ToolResult {
                result: ToolResult {
                    call_id,
                    content: text("Shown."),
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
                    awaits: None,
                    recorded: None,
                    names: None,
                },
                duration_ms: None,
            },
        )
        .after(
            300,
            Event::TurnDelta {
                text: answer.into(),
            },
        )
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(900)),
                    first_word_ms: Some(crate::Millis::new(1_200)),
                    total_ms: crate::Millis::new(1_400),
                },
                error: None,
            },
        )
}

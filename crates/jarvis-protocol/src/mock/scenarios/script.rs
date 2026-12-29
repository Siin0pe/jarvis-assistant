//! Builds the scripted streams: envelopes with increasing `seq` and `tsMs`.

use serde_json::Value;

use crate::event::{Event, EventEnvelope};
use crate::ids::{PluginId, ToolCallId, TurnId};
use crate::permission::Decision;
use crate::tool::{ToolCall, ToolContent, ToolOutcome, ToolResult};

/// Builds envelopes with increasing `seq` and `tsMs`.
pub(super) struct Script {
    seq: u64,
    ts_ms: u64,
    turn: Option<TurnId>,
    events: Vec<EventEnvelope>,
}

impl Script {
    pub(super) fn new(turn: Option<&str>) -> Self {
        Self {
            seq: 0,
            ts_ms: 10_000,
            turn: turn.map(TurnId::new),
            events: Vec::new(),
        }
    }

    /// Appends `event`, `ms` after the previous one. A result whose call
    /// ran in the script lasts, as the core measures it, from its call to
    /// its result.
    pub(super) fn after(mut self, ms: u64, mut event: Event) -> Self {
        self.seq += 1;
        self.ts_ms += ms;
        if let Event::ToolResult {
            result,
            duration_ms: duration_ms @ None,
        } = &mut event
        {
            *duration_ms = self
                .started_ms(&result.call_id)
                .map(|at| crate::Millis::new(self.ts_ms - at));
        }
        let turn_id = if outside_turn(&event) {
            None
        } else {
            self.turn.clone()
        };
        self.events.push(EventEnvelope {
            seq: self.seq,
            ts_ms: crate::Millis::new(self.ts_ms),
            turn_id,
            event,
        });
        self
    }

    /// The voice's first sound, `ms` after the previous event and
    /// `after_ms` after the end of speech: the core publishes
    /// `turn.first_word` just before `speech.state`.
    pub(super) fn first_sound(self, ms: u64, after_ms: u64) -> Self {
        let after_ms = crate::Millis::new(after_ms);
        self.after(ms, Event::TurnFirstWord { after_ms })
            .after(0, Event::SpeechState { speaking: true })
    }

    /// When the call `id` started, if it ran in the script.
    fn started_ms(&self, id: &ToolCallId) -> Option<u64> {
        self.events
            .iter()
            .rev()
            .find_map(|envelope| match &envelope.event {
                Event::ToolCall { call } if &call.id == id => Some(envelope.ts_ms.get()),
                _ => None,
            })
    }

    /// Following events belong to another turn.
    pub(super) fn turn(mut self, turn: &str) -> Self {
        self.turn = Some(TurnId::new(turn));
        self
    }

    pub(super) fn done(self) -> Vec<EventEnvelope> {
        self.events
    }
}

/// Whether the core publishes `event` with no turn id: the state of the
/// model, the voice, listening, the profile and the shortcuts
/// (`publish(None, …)` in `jarvis-core` and the shell), and what is not
/// about one turn (levels, telemetry, plugins, theme, settings, updates,
/// what comes next).
fn outside_turn(event: &Event) -> bool {
    matches!(
        event,
        Event::ModelHealth { .. }
            | Event::VoiceHealth { .. }
            | Event::ListenState { .. }
            | Event::ListenWoke { .. }
            | Event::ListenPartial { .. }
            | Event::ProfileChanged { .. }
            | Event::VoiceOutput { .. }
            | Event::VoiceMode { .. }
            | Event::ShortcutsState { .. }
            | Event::VoiceLevel { .. }
            | Event::TelemetryTick { .. }
            | Event::PluginState { .. }
            | Event::ConnectionState { .. }
            | Event::ConnectionRemoved { .. }
            | Event::ThemeChanged { .. }
            | Event::SettingsChanged { .. }
            | Event::UpdateState { .. }
            | Event::UpcomingChanged { .. }
            | Event::WeatherChanged { .. }
            | Event::SessionChanged { .. }
            | Event::ModelsState { .. }
            | Event::PopupShown { .. }
            | Event::PopupClosed { .. }
    )
}

pub(super) fn text(text: &str) -> Vec<ToolContent> {
    vec![ToolContent::Text { text: text.into() }]
}

/// One call of `plugin`'s `tool`: `decision` is `None` in a plan, `Allow`
/// once it runs.
pub(super) fn tool_call(
    id: &str,
    plugin: &str,
    tool: &str,
    arguments: Value,
    summary: &str,
) -> impl Fn(Option<Decision>) -> ToolCall {
    let (id, plugin, tool, summary) = (
        id.to_owned(),
        plugin.to_owned(),
        tool.to_owned(),
        summary.to_owned(),
    );
    move |decision| ToolCall {
        id: ToolCallId::new(id.clone()),
        plugin_id: PluginId::new(plugin.clone()),
        tool: tool.clone(),
        arguments: arguments.clone(),
        decision,
        summary: Some(summary.clone()),
        label: None,
    }
}

/// A call's result, in text.
pub(super) fn tool_result(id: &str, content: &str, outcome: ToolOutcome) -> Event {
    Event::ToolResult {
        result: ToolResult {
            call_id: ToolCallId::new(id),
            content: text(content),
            outcome,
            undo: None,
            receipt: None,
            awaits: None,
            answer: None,
            names: None,
        },
        duration_ms: None,
    }
}

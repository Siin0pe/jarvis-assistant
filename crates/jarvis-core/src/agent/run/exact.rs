//! The words a plugin wrote for the user, taken out of a plan's results
//! (ADR-0166). `written.rs` says them.

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PluginId, ToolCall, ToolResult};

use crate::agent::ports::PlanGate;

/// The words of one call.
pub(super) struct Exact {
    pub(super) plugin: PluginId,
    /// Whether the call only read: what it says no longer matters once its
    /// plugin is called again, « décale le rappel » lists, then updates.
    pub(super) reads: bool,
    pub(super) text: String,
}

/// What one plan's calls wrote.
#[derive(Default)]
pub(super) struct PlanWords {
    /// The plugins called.
    pub(super) plugins: Vec<PluginId>,
    pub(super) exact: Vec<Exact>,
}

impl PlanWords {
    /// Takes the words out of `call`'s `result`, if any. An outside server
    /// never speaks for Jarvis.
    pub(super) fn take(
        &mut self,
        gate: &dyn PlanGate,
        call: &ToolCall,
        result: &mut ToolResult,
        lang: Lang,
    ) {
        self.plugins.push(call.plugin_id.clone());
        let Some(answer) = result.answer.take() else {
            return;
        };
        let outside = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX)
            || gate.untrusted_output(call);
        if !outside {
            self.exact.push(Exact {
                plugin: call.plugin_id.clone(),
                reads: gate.changes_nothing(call),
                text: answer.get(lang).to_owned(),
            });
        }
    }
}

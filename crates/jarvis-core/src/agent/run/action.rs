//! A turn that runs the one call the user asked from a plugin's surface
//! (`tool.run`): reviewed by the gate and announced like any call, without
//! the model.

use jarvis_protocol::{EngineEvent, RequestedAction, ToolCall, ToolCallId, Turn};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::deferred::Deferred;
use super::parts::Parts;
use super::plan::{Within, run_plan};
use super::seen::Seen;
use super::stop::{Stop, race};

/// Runs `action` as the turn's only step. A tool that is not one of the
/// plugin's own, or whose plugin does not run, fails the turn and runs
/// nothing: a surface only runs its own plugin's tools.
pub(super) async fn run(
    parts: &Parts,
    turn: &Turn,
    action: &RequestedAction,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let registered = race(cancel, parts.tools.tools()).await?;
    let owned = registered
        .iter()
        .any(|tool| tool.plugin_id == action.plugin_id && tool.spec.name == action.tool);
    if !owned {
        return Err(Stop::Failed(format!(
            "{} is not a running tool of {}",
            action.tool,
            action.plugin_id.as_str()
        )));
    }
    let call = ToolCall {
        id: ToolCallId::new(format!("{}.1", turn.id.as_str())),
        // Copies: the turn's context keeps the action.
        plugin_id: action.plugin_id.clone(),
        tool: action.tool.clone(),
        arguments: action.arguments.clone(),
        decision: None,
        summary: None,
        label: None,
    };
    // No model reads the results: the conversation is dropped with the turn.
    let mut messages = Vec::new();
    let mut seen = Seen::default();
    // Only the plugin's own tool runs, never one of the core's that end a
    // turn (`listen.pause`, `turn.stop`): the turn ends with its result.
    // A window's action names its tool: nothing is deferred, nothing loads.
    let deferred = Deferred::default();
    run_plan(
        parts,
        Within {
            turn,
            deferred: &deferred,
            reading: None,
            earlier_ids: &[],
        },
        vec![(String::new(), call)],
        cancel,
        events,
        &mut messages,
        &mut seen,
    )
    .await?;
    Ok(())
}

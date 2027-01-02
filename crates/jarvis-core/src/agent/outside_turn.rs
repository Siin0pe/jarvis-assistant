//! A read a plugin's window asks (`tool.run`), run at once outside any turn
//! when the gate lets it run unseen: no plan, no card, no history, and no
//! model reads its result.

use jarvis_protocol::{Lang, RequestedAction, ToolCall, ToolCallId, ToolResult, TurnId};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::calls::error_result;
use super::run::{Parts, TOOL_TIMEOUT};

/// Runs `action` when it is a running tool of its plugin that the gate
/// lets run unseen; `None` for any other call, which then needs a turn.
/// The call stops after [`TOOL_TIMEOUT`], as a turn's does.
pub(super) async fn run(parts: &Parts, action: &RequestedAction, lang: Lang) -> Option<ToolResult> {
    let owned = parts
        .tools
        .tools()
        .await
        .iter()
        .any(|tool| tool.plugin_id == action.plugin_id && tool.spec.name == action.tool);
    if !owned {
        return None;
    }
    // One id for the call and for the plugin's log (`jarvis/turnId`): the
    // read belongs to no turn.
    let id = Uuid::now_v7().to_string();
    let call = ToolCall {
        id: ToolCallId::new(format!("{id}.1")),
        // Copies: the port lends the action, the call owns its parts.
        plugin_id: action.plugin_id.clone(),
        tool: action.tool.clone(),
        arguments: action.arguments.clone(),
        decision: None,
        summary: None,
        label: None,
    };
    let call = parts.gate.unseen(call, lang).await?;
    let turn_id = TurnId::new(id);
    // Dropped with the call: a call that timed out is told it is cancelled.
    let cancel = CancellationToken::new();
    let _cancel_on_drop = cancel.clone().drop_guard();
    let mut result = tokio::select! {
        result = parts.tools.call(&turn_id, lang, &call, cancel) => result,
        () = tokio::time::sleep(TOOL_TIMEOUT) => error_result(
            &call.id,
            format!("the tool did not answer within {} s", TOOL_TIMEOUT.as_secs()),
        ),
    };
    // No turn, permission card or receipt reads them, and the HUD holds none.
    result.names = None;
    result.recorded = None;
    Some(result)
}

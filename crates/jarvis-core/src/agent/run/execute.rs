//! Runs one allowed call of a plan: the core's own tools in the loop, the
//! plugins' and the connections' through the executor.

use std::time::Duration;

use jarvis_protocol::{CORE_PLUGIN, ToolCall, ToolResult, TurnId};
use tokio_util::sync::CancellationToken;

use super::super::calls::{error_result, text_result};
use super::super::skills::{self, LOAD_SKILL};
use super::deferred::{Deferred, TOOLS_LOAD};
use super::parts::Parts;
use crate::account_tool;
use crate::connections_tool;
use crate::memory_tool;
use crate::plugins_tool;
use crate::quiet_tool;
use crate::settings_tool;
use crate::ui_show::{self, UI_SHOW};

/// Longest wait for one tool call (spec §6.2).
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs one allowed call: the core's own tools here, the others through the
/// executor, within [`TOOL_TIMEOUT`], except `connections.link`, which waits
/// for the user to sign in; `None` when the turn is cancelled first.
pub(super) async fn execute(
    parts: &Parts,
    deferred: &Deferred,
    turn_id: &TurnId,
    call: &ToolCall,
    cancel: &CancellationToken,
) -> Option<ToolResult> {
    // The tool's name only: its arguments may hold a file's or a mail's content.
    tracing::debug!(tool = %call.tool, plugin = %call.plugin_id.as_str(), "running a tool call");
    if call.plugin_id.as_str() == CORE_PLUGIN {
        if call.tool == LOAD_SKILL {
            return Some(skills::load(&parts.skills, call));
        }
        if call.tool == TOOLS_LOAD {
            return Some(deferred.load(call));
        }
        // The turn's relay pauses listening or cuts the voice when it sees
        // the call; the loop then ends the turn.
        if let Some(quiet) = quiet_tool::quiet(call) {
            return Some(text_result(&call.id, quiet_tool::result(quiet).to_owned()));
        }
        // `ui.show` only checks the view here: the orchestrator opens it.
        if call.tool == UI_SHOW {
            return Some(match ui_show::view(call) {
                Ok(view) => text_result(&call.id, ui_show::result(&view)),
                Err(err) => error_result(&call.id, &format!("unknown view: {err}")),
            });
        }
    }
    // Its wait is the user's, in the browser, and ends within the
    // connector's own limit on a sign-in (ADR-0134).
    if account_tool::is_link(call) {
        let linked = cancel
            .run_until_cancelled(account_tool::run(&parts.connections_tool, call))
            .await?;
        return Some(match linked {
            Ok(text) => text_result(&call.id, text),
            Err(reason) => error_result(&call.id, &reason),
        });
    }
    let run = async {
        if settings_tool::is_settings_tool(call) {
            return match settings_tool::run(&parts.settings, turn_id, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if memory_tool::is_remember(call) {
            return match memory_tool::run(&parts.memory_tool, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if plugins_tool::is_list(call) {
            return match plugins_tool::list(&parts.plugins_tool) {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if plugins_tool::is_enable(call) {
            return match plugins_tool::run(&parts.plugins_tool, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        if connections_tool::is_add(call) {
            return match connections_tool::run(&parts.connections_tool, call).await {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        parts.tools.call(turn_id, call, cancel.clone()).await
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => None,
        result = run => Some(result),
        () = tokio::time::sleep(TOOL_TIMEOUT) => Some(error_result(
            &call.id,
            &format!("the tool did not answer within {} s", TOOL_TIMEOUT.as_secs()),
        )),
    }
}

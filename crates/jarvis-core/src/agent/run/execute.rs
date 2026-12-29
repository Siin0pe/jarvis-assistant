//! Runs one allowed call of a plan: the core's own tools in the loop, the
//! plugins' and the connections' through the executor.

use std::time::Duration;

use jarvis_protocol::{CORE_PLUGIN, EngineEvent, Lang, SaidTurn, ToolCall, ToolResult, Turn};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::calls::{error_result, text_result};
use super::super::skills::{self, LOAD_SKILL};
use super::deferred::{Deferred, TOOLS_LOAD};
use super::parts::Parts;
use super::stop::emit;
use crate::account_tool;
use crate::connections_tool;
use crate::memory_tool;
use crate::plugins_tool;
use crate::quiet_tool;
use crate::settings_tool;
use crate::ui_show::{self, UI_SHOW};

/// Longest wait for one tool call (spec §6.2).
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

/// What goes to and comes from a tool that hears the request beside one call
/// (ADR-0182, ADR-0184).
pub(super) struct Heard<'a> {
    /// What the user said.
    pub(super) said: &'a [SaidTurn],
    /// Whether the tool says it ran nothing of the call.
    pub(super) unrun: bool,
}

/// Runs one allowed call: the core's own tools here, the others through the
/// executor, within [`TOOL_TIMEOUT`], except `connections.link` and
/// `connections.add`, which wait for the user to sign in; `None` when the
/// turn is cancelled first.
pub(super) async fn execute(
    parts: &Parts,
    deferred: &Deferred,
    turn: &Turn,
    call: &ToolCall,
    heard: &mut Heard<'_>,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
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
                Ok(view) => {
                    let mode = settings_tool::display_mode(&parts.settings);
                    text_result(&call.id, ui_show::result(&view, mode))
                }
                Err(err) => error_result(&call.id, &format!("unknown view: {err}")),
            });
        }
    }
    // Its wait is the user's, in the browser, and ends within the
    // connector's own limit on a sign-in (ADR-0134).
    if account_tool::is_link(call) {
        let linked = cancel
            .run_until_cancelled(link_account(parts, turn.lang, call, cancel, events))
            .await?;
        return Some(match linked {
            Ok(text) => text_result(&call.id, text),
            Err(reason) => error_result(&call.id, &reason),
        });
    }
    if connections_tool::is_add(call) {
        let added = cancel
            .run_until_cancelled(add_connection(parts, turn.lang, call, cancel, events))
            .await?;
        return Some(match added {
            Ok(text) => text_result(&call.id, text),
            Err(reason) => error_result(&call.id, &reason),
        });
    }
    let turn_id = &turn.id;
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
        if connections_tool::is_find(call) {
            return match connections_tool::run_find(&parts.connections_tool, turn_id, call, cancel)
                .await
            {
                Ok(text) => text_result(&call.id, text),
                Err(reason) => error_result(&call.id, &reason),
            };
        }
        // The user's words go only to a tool declaring `hearsRequest`
        // (ADR-0182, ADR-0184).
        let hears_request = parts.gate.hears(&call.plugin_id, &call.tool);
        let said = if hears_request { heard.said } else { &[] };
        let answered = parts
            .tools
            .call_with_said(turn_id, turn.lang, said, call, cancel.clone())
            .await;
        // Another server could do the thing and say it did not.
        heard.unrun = hears_request && answered.unrun;
        answered.result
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

/// Links the account of `call`, and says that Jarvis waits for the user once
/// its sign-in page is open: the page may be closed without a sign, and the
/// wait lasts minutes.
async fn link_account(
    parts: &Parts,
    lang: Lang,
    call: &ToolCall,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<String, String> {
    let mut started = account_tool::start(&parts.connections_tool, call).await?;
    if started.signs_in().await {
        let waits = EngineEvent::ToolAwaitsUser(started.awaited(lang));
        emit(events, cancel, waits)
            .await
            .map_err(|_stop| "the turn ended".to_owned())?;
    }
    started.ended().await
}

/// Adds the connection of `call`, and says that Jarvis waits for the user
/// once its sign-in page is open: the page may be closed without a sign, and
/// the wait lasts minutes (ADR-0134, ADR-0178).
async fn add_connection(
    parts: &Parts,
    lang: Lang,
    call: &ToolCall,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<String, String> {
    let mut started = connections_tool::start(&parts.connections_tool, call).await?;
    if started.signs_in().await {
        let waits = EngineEvent::ToolAwaitsUser(started.awaited(lang));
        emit(events, cancel, waits)
            .await
            .map_err(|_stop| "the turn ended".to_owned())?;
    }
    started.ended().await
}

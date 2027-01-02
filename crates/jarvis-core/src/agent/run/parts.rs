//! What one turn of the agent loop needs: the model, the tools it may run,
//! the gate that reviews them, and the core's own tools' links (spec §6.2).
//! A leaf of the module.

use std::sync::Arc;

use jarvis_protocol::ChatModel;
use parking_lot::{Mutex, RwLock};

use super::super::earlier_ids::CallNames;
use super::super::ports::{PlanGate, ToolExecutor};
use super::super::skills::Skills;
use super::closest::ClosestTools;
use crate::connections_tool::ConnectionLink;
use crate::memory::Memory;
use crate::memory_tool::MemoryLink;
use crate::plugins_tool::PluginLink;
use crate::settings_tool::SettingsLink;

/// What a turn needs.
#[derive(Clone)]
pub(crate) struct Parts {
    pub(crate) model: Arc<dyn ChatModel>,
    pub(crate) tools: Arc<dyn ToolExecutor>,
    pub(crate) gate: Arc<dyn PlanGate>,
    pub(crate) skills: Arc<RwLock<Skills>>,
    /// Object names returned by built-in plugins' trusted calls, kept by call
    /// id and pruned to the current history on each turn (ADR-0239).
    pub(crate) call_names: Arc<Mutex<CallNames>>,
    /// Recalls what earlier conversations asked (EF-29); `None` without a
    /// memory.
    pub(crate) memory: Option<Arc<Memory>>,
    /// What answers `settings.get` and `settings.set`; the tools
    /// are not offered until it is bound.
    pub(crate) settings: SettingsLink,
    /// What answers `memory.remember`; the tool is not offered
    /// until it is bound.
    pub(crate) memory_tool: MemoryLink,
    pub(crate) plugins_tool: PluginLink,
    /// What answers `connections.add`; the tool is not offered until it
    /// is bound.
    pub(crate) connections_tool: ConnectionLink,
    /// Finds the waiting tools close to the request; without it, they wait
    /// for the model to ask.
    pub(crate) closest: Option<Arc<ClosestTools>>,
}

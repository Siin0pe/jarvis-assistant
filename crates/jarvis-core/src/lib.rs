//! Jarvis agent engine.
//!
//! Hosts the [`Orchestrator`], which conducts the turns and publishes them on
//! the [`EventBus`]; the agent loop, [`AgentLoop`]; the sentence splitter
//! for the voice; the direct commands of an utterance, [`DirectCommand`]; the
//! model profiles; the permission gate; the [`SessionManager`], which records
//! the conversations and reads the history back; the [`Memory`], which keeps
//! their requests and recalls them; the [`ListenController`], which conducts
//! the listening states and their timers; the [`Telemetry`] a visible HUD
//! gets; the [`PluginHost`] with its [`ToolRegistry`]; and the
//! [`ConnectionHost`], whose MCP servers online sit beside the plugins.
//! [`claim`] judges an answer that called no tool, as the agent loop does.
//!
//! # Example
//!
//! ```
//! use jarvis_core::SentenceSplitter;
//!
//! let mut splitter = SentenceSplitter::new();
//! assert_eq!(splitter.feed("Bonjour ! Comment"), ["Bonjour !"]);
//! assert_eq!(splitter.flush().as_deref(), Some("Comment"));
//! ```

#![forbid(unsafe_code)]
mod account_tool;
mod agent;
mod clock;
mod connections;
mod connections_tool;
mod core_label;
mod direct_command;
mod events;
mod listen;
mod mail_plugin;
mod memory;
mod memory_tool;
mod messages;
mod model_install;
mod model_markup;
mod models_folder;
mod models_move;
mod onboarding;
mod orchestrator;
mod permissions;
mod plugins;
mod plugins_tool;
mod profiles;
mod quiet_tool;
mod recognition;
mod selected_models;
mod sentence;
mod sessions;
mod settings_tool;
mod status;
mod telemetry;
mod ui_show;
mod upcoming;
mod update;
mod weather;

pub use agent::{
    AgentLoop, Claim, ENGINE_EVENTS_KEPT, PlanFacts, PlanGate, RegisteredTool, Reviewed,
    ToolExecutor, Verdict, claim,
};
pub use clock::Clock;
pub use connections::{CONNECT_TIMEOUT, ConnectionHost, ServerSearch};
pub use connections_tool::ConnectionLink;
pub use direct_command::{DirectCommand, StepVerb};
pub use events::{Delivery, EVENTS_KEPT, EventBus};
pub use jarvis_protocol::PROTOCOL_VERSION;
pub use jarvis_protocol::WakeSource;
pub use listen::{Cue, FollowUp, ListenController, ListenTimeouts, SESSION_END, Said};
pub use memory::Memory;
pub use memory_tool::MemoryLink;
pub use model_install::{ListeningReady, ModelInstaller, ModelReady, PROGRESS_TICK};
pub use models_folder::ModelsFolderService;
pub use models_move::ModelsMoveGate;
pub use onboarding::{
    JourneyHost, JourneySelection, LanguageGate, Onboarding, OnboardingHost,
    policy as onboarding_policy,
};
pub use orchestrator::{
    AddedProfile, BetweenAnswers, Cards, Orchestrator, OrchestratorConfig, OrchestratorPorts,
    Profiles, SpokenAnswer, TurnMeasures,
};
pub use permissions::{ObjectReader, OwnFolders, PathLookup, PathResolver, PermissionGate};
pub use plugins::{
    BuiltinPlugin, PLUGIN_NOTICES_KEPT, PLUGIN_START_LIMIT, PluginHost, ToolRegistry, VoiceOutput,
};
pub use plugins_tool::PluginLink;
pub use profiles::{AwaitingInstall, ProfileError, ProfileManager};
pub use recognition::RecognitionChoice;
pub use selected_models::{LanguageSelection, RecognitionSelection, SelectedModels};
pub use sentence::SentenceSplitter;
pub use sessions::SessionManager;
pub use settings_tool::{SettingsLink, ShortcutKeys};
pub use status::StatusBoard;
pub use telemetry::{TELEMETRY_TICK, Telemetry};
pub use upcoming::{
    HiddenFlag, REFRESH_EVERY as UPCOMING_REFRESH_EVERY, Upcoming, UpcomingReader, UpcomingWatch,
};
pub use update::{
    AutoCheck, BeforeExit, CHECK_EVERY, Channel, PROGRESS_TICK as UPDATE_PROGRESS_TICK, Turns,
    UpdateManager, UpdatePorts,
};

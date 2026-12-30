//! Contracts shared between the core, voice, shell and CLI.
//!
//! Only types, traits and the validation of those types live here. Every type that crosses the
//! HUD boundary derives [`ts_rs::TS`]: `cargo test` regenerates the TypeScript
//! bindings in the HUD (ADR-0006).
//!
//! Serialization conventions:
//! - message enums are tagged with `type`, using the names of the spec
//!   (`turn.started`, `voice.final`…);
//! - other enums are `snake_case` strings, fields are `camelCase`, in JSON
//!   in `config.toml`, `permissions.toml` and the plugin manifest alike
//!   (checked when the crate builds, see `build.rs`);
//! - identifiers are strings, numbers stay below 2^53.
//!
//! # Example
//!
//! The HUD and the CLI send [`Command`]s as JSON; the core parses them:
//!
//! ```
//! use jarvis_protocol::Command;
//!
//! let command: Command = serde_json::from_str(r#"{"type":"status"}"#)?;
//! assert_eq!(command, Command::Status);
//!
//! // Unknown fields are refused (ADR-0007).
//! let extra = r#"{"type":"turn.interrupt","turnId":"t1","x":1}"#;
//! assert!(serde_json::from_str::<Command>(extra).is_err());
//! # Ok::<(), serde_json::Error>(())
//! ```

#![forbid(unsafe_code)]
pub mod attachment;
pub mod autostart;
pub mod chat;
pub mod command;
pub mod connection;
pub mod context_size;
pub mod cpu;
pub mod display;
pub mod event;
pub mod feed;
pub mod folder;
pub mod gpu;
pub mod history;
pub mod i18n;
pub mod ids;
pub mod mcp;
pub mod memory;
pub mod model;
pub mod model_file;
pub mod model_install;
pub mod models_folder;
pub mod notice;
pub mod onboarding;
pub mod permission;
pub mod pipe;
pub mod plugin;
pub mod popup;
pub mod process;
mod required;
pub mod said;
pub mod screen_reading;
pub mod settings;
pub mod shortcut;
pub mod spoken_name;
pub mod stop_words;
pub mod theme;
pub mod tool;
pub mod traits;
pub mod turn;
pub mod units;
pub mod upcoming;
pub mod update;
pub mod verdict;
pub mod voice;
pub mod voice_models;
pub mod weather;

#[cfg(any(test, feature = "mock"))]
pub mod mock;

pub use attachment::{AttachedFiles, AttachedFilesError};
pub use autostart::Autostart;
pub use chat::{
    ChatError, ChatEvent, ChatFinish, ChatMessage, ChatRequest, FinishReason, RequestedToolCall,
    Thinking,
};
pub use command::{Command, CommandError, CommandOutcome, CoreStatus, HudScreen};
pub use connection::{
    ACCOUNT_ADDRESS_MAX_CHARS, AccountAddress, CONNECTION_ENV_MAX, CONNECTION_ENV_VALUE_MAX_CHARS,
    CONNECTION_OWNER_PREFIX, CONNECTION_PROGRAM_MAX_BYTES, CONNECTION_TEXT_MAX_CHARS,
    CONNECTION_URL_MAX_BYTES, CatalogueEntry, CatalogueId, CatalogueSignIn, ClientRegistration,
    ConnectError, Connection, ConnectionArgument, ConnectionAuthorization, ConnectionCard,
    ConnectionChange, ConnectionCommand, ConnectionConsent, ConnectionEnvName, ConnectionEnvValue,
    ConnectionEnvVariable, ConnectionFailure, ConnectionInfo, ConnectionInputError,
    ConnectionMetadata, ConnectionReading, ConnectionSearch, ConnectionSecret, ConnectionState,
    ConnectionStore, ConnectionText, ConnectionTool, ConnectionUrl, ConnectionVault, FoundServer,
    KnownIds, KnownServer, KnownServices, KnownSuggestion, KnownTool, McpConnector,
    OfficialService, RegistryEntry, RegistryError, RegistryRemote, SERVICE_ICON_MAX_CHARS,
    ServerOrigin, ServerRegistry, ServiceIcon, ServiceLink, validate_local,
};
pub use context_size::ContextSize;
pub use cpu::{CpuProbe, Hardware};
pub use display::{DisplayMode, DisplaySettings, PixelSize, ScreenInfo};
pub use event::{EVENT_TYPES, Event, EventEnvelope, HudView};
pub use feed::Feed;
pub use folder::JarvisFolder;
pub use gpu::{GpuBackend, GpuProbe, GpuSample, GraphicsCard, GraphicsChoice};
pub use history::{
    Exchange, HISTORY_PAGE_MAX, HISTORY_PREVIEW_CHARS, HistoryCursor, HistoryPage, HistoryQuery,
    PageSize, RECENT_EXCHANGES_MAX, SessionHead, SessionSummary,
};
pub use i18n::{
    CATALOGUE_MAX_BYTES, Catalogue, CatalogueError, CatalogueSource, Catalogues, FALLBACK_LANGUAGE,
    MessageArgs, PluginCatalogues,
};
pub use ids::{
    ConnectionId, MemoryId, ModelProfileId, NoticeId, PlanId, PluginId, PopupId, SessionId,
    ToolCallId, TurnId,
};
pub use mcp::{
    AttachedServer, CallCard, CallObject, CallRefusal, CardDetail, McpLauncher, McpSession,
    NextEventRequest, NoticeSender, ObjectKind, ObjectTool, ServerHost,
};
pub use memory::{
    MEMORY_ITEM_MAX_BYTES, MemoryCursor, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite,
    MemoryStore, same_task, task_words_match,
};
pub use model::{
    CATALOGUE_CONTEXT, CUSTOM_PROFILE, CatalogueModel, CatalogueTier, LARGE_CONTEXT,
    LOCAL_MODEL_SERVER, ModelHealth, ModelProfile, ModelStrength, ProfileOrigin, SavedProfiles,
};
pub use model_file::{ModelFileError, ModelFileHead, ModelFiles};
pub use model_install::{
    InstallOutcome, InstallPhase, InstallProgress, ModelFailure, ModelInstall, ModelItem,
    ModelItemStatus, ModelPart, ModelStore, ModelStoreError, NeededModel,
};
pub use models_folder::{
    MissingModels, ModelsFolder, ModelsFolderCheck, ModelsFolderCopy, ModelsFolderDestination,
    ModelsFolderError, ModelsFolderFailure, ModelsFolderInfo, ModelsFolderMove, ModelsFolderPlace,
    ModelsFolderProblem, ModelsFolderProgress, ModelsFolderReport, ModelsFolderState,
    ModelsLocation, ModelsPath, ModelsRelocation, PreviousModelsFolder, WantedModels,
};
pub use notice::{
    Notice, NoticeAction, NoticeLevel, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD,
    PluginNotice, PluginNoticeAction, PluginNoticeClear,
};
pub use onboarding::{
    MINIMUM_DRIVER_MAJOR, MachineState, OnboardingProgress, OnboardingState, OnboardingStep,
    Processor,
};
pub use permission::{
    AlwaysOffer, Decision, PermissionReason, PermissionRequest, PermissionRule, PermissionSettings,
    PlannedCall, RuleError, ToolPlan, UserDecision,
};
pub use pipe::{Hello, PipeFrame, check_version};
pub use plugin::{
    CORE_PLUGIN, CORE_TOOLS, CoreToolName, DuplicateKind, EngineSurface, EventScope, FileOpener,
    FrontSurface, HookTopic, InterfaceSurface, MailUse, ManifestError, McpServerDecl, PLUGIN_API,
    PathLookup, PluginIcon, PluginInfo, PluginManifest, PluginMeta, PluginPermission, PluginState,
    PluginWindow, RadialAction, RadialEntry, RequirementError, Requirements, SUGGESTION_MAX_CHARS,
    SettingDecl, SettingKind, SettingValue, Shortcut, THEME_TOKENS, ToolAccess, ToolConfirmation,
    ToolEffect, ToolPolicy, ToolRules, WIDGET_COMMANDS, Widget, WidgetSlot, event_scope,
};
pub use popup::{
    AnswerPart, ChangeStatus, DiffLine, FileChangePopup, LookMode, LookRect, OfficeApp,
    OfficeChangesPopup, PopupAction, PopupActionRole, PopupDecl, PopupError, PopupSurface,
    PopupSurfaceKind, PrivacyNote, ScreenExchange, ScreenLookPopup, SlideRender, SourcesPopup,
    WebSource,
};
pub use process::ProcessExit;
pub use said::{SaidResult, SaidTurn};
pub use screen_reading::{PROJECTOR_PLACE, ProjectorPlace, ScreenReading};
pub use settings::{AudioDevice, CoreSettings, FunctionBar, QuietHours, SettingsError};
pub use shortcut::{ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts};
pub use theme::{Appearance, Theme};
pub use tool::{
    Awaits, Localized, MCP_META_ANSWER, MCP_META_AWAITS, MCP_META_LANG, MCP_META_NAMES,
    MCP_META_SAID, MCP_META_TURN_ID, MCP_META_UNRUN, ToolCall, ToolContent, ToolLabel, ToolOutcome,
    ToolResult, ToolSpec, Undo, link_line, link_line_len,
};
pub use traits::{
    AnswerStream, ChatModel, Engine, EngineError, EngineEvent, LaunchSettings, McpServerSpec,
    ModelEndpoint, ModelError, ModelServer, PermissionStore, PluginEngineSpec, PluginNoticeMessage,
    PluginStore, ProfileStore, RecordedSettings, RequestedAction, SecretValues, SessionStore,
    SettingsStore, SkillDoc, SpeechJudge, SpokenIntent, StoreError, TokenUsage, TurnContext,
    VoiceError, VoiceLink,
};
pub use turn::{LatencyStats, Session, TURN_SPAN, Turn, TurnError, TurnStatus, UserInput};
pub use units::{Bytes, Gib, Mib, Millis, Timestamp};
pub use upcoming::{PLUGIN_UPCOMING_METHOD, PluginUpcoming, UpcomingItem};
pub use update::{
    AvailableUpdate, DownloadOutcome, UpdateChannel, UpdateNotes, UpdateState, Updater,
    UpdaterError,
};
pub use voice::{
    Lang, ListenState, RecognitionModel, VoiceEvent, VoiceHealth, VoiceInfo, VoiceLevels,
    VoiceMode, WakeSource, voice_sample,
};
pub use voice_models::{VoiceEngine, VoiceModelSpec, VoiceModels, VoiceModelsError};
pub use weather::{PLUGIN_WEATHER_METHOD, PluginWeather, Sky, WeatherReading};

/// Version of the protocol exchanged between components.
///
/// Bump it on any breaking change to a serialized type.
pub const PROTOCOL_VERSION: u32 = 96;

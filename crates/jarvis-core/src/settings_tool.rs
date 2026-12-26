//! The core tools `settings.get` and `settings.set`: the model
//! reads Jarvis's own settings and changes one at a time. The agent loop
//! offers and runs them, the permission gate asks for the sensitive ones,
//! the orchestrator answers them: all read the tools' contract here.
//!
//! The model can never widen what it may do: [`SETTINGS`] is the whole list
//! of what it can change, and the permissions (each tool's permission,
//! rules, protected and forbidden folders) are not in it. A change is a
//! [`Change`], a type that cannot hold one of them (ADR-0007, ADR-0030).

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    Appearance, CORE_PLUGIN, CommandError, CoreSettings, CoreToolName, DisplayMode, HudView, Lang,
    ModelProfileId, SettingsError, ShortcutAction, ToolCall, ToolCallId, ToolSpec, TurnId,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

mod table;
pub(crate) mod wording;

pub(crate) use table::{DISPLAY_MODE, SETTINGS, Setting, Target};

/// Name of the core tool that reads the settings.
pub(crate) const SETTINGS_GET: &str = CoreToolName::SettingsGet.as_str();
/// Name of the core tool that changes one setting.
pub(crate) const SETTINGS_SET: &str = CoreToolName::SettingsSet.as_str();

/// A change the model asked for, its value already of the setting's type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    /// The setting, one of [`SETTINGS`].
    pub(crate) setting: &'static Setting,
    /// What it becomes.
    pub(crate) value: NewValue,
    /// The same, as the tools write it; for a [`NewValue::View`], the word
    /// the model wrote, which the setting never becomes.
    pub(crate) after: Value,
}

/// The new value, by the path that applies it (the one the HUD uses).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NewValue {
    /// A field of [`CoreSettings`] (`settings.update`), at its JSON pointer.
    Core(&'static str, Value),
    /// `voice.output`.
    VoiceOutput(bool),
    /// `theme.select`.
    Appearance(Appearance),
    /// `profile.select`.
    Profile(ModelProfileId),
    /// `shortcut.set`.
    Shortcut(ShortcutAction, String),
    /// Not a value of the setting: a view of Jarvis's own window that the
    /// model asks for as a `displayMode`, opened as `ui.show` does.
    View(HudView),
}

/// The arguments of `settings.set`, parsed strictly: the model's output is
/// untrusted (ADR-0007). Flat, not an enum tagged by `key` (AGENTS.md).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetArgs {
    key: String,
    value: Value,
}

/// `settings.get` takes no argument.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GetArgs {}

/// What the model is told when it asks to change what it cannot.
const NOT_YOURS: &str = "The permissions (each tool's permission, rules, protected folders) \
and the plugins are changed only by the user, on the settings screen.";

/// The change `settings.set` with `arguments` asks for.
///
/// # Errors
///
/// A reason the model can read: an unknown setting or field, a value that is
/// not of the setting's type, or one [`CoreSettings::check`] refuses.
pub(crate) fn change(arguments: &Value) -> Result<Change, String> {
    let SetArgs { key, value } = SetArgs::deserialize(arguments)
        .map_err(|err| format!("settings.set takes a key and a value: {err}"))?;
    let Some(setting) = SETTINGS.iter().find(|setting| setting.key == key) else {
        return Err(format!(
            "{key:?} is not a setting you can change. {NOT_YOURS}"
        ));
    };
    let (value, after) = match new_value(setting, &value) {
        Ok(new) => (new, value),
        Err(ValueError::Rule(err)) => return Err(err.to_string()),
        Err(ValueError::Type(err)) => switch(&value)
            .and_then(|on| Some((new_value(setting, &on).ok()?, on)))
            .ok_or_else(|| format!("{key} takes {}: {err}", setting.takes))?,
    };
    Ok(Change {
        setting,
        value,
        after,
    })
}

/// Why [`new_value`] refused a value: wrong JSON type (so `"on"` and `"off"`
/// can still be tried for a switch), or a rule of [`CoreSettings::check`].
enum ValueError {
    Type(serde_json::Error),
    Rule(SettingsError),
}

/// `value` by the path that applies `setting`, when it has its type and
/// passes [`CoreSettings::check`].
fn new_value(setting: &Setting, value: &Value) -> Result<NewValue, ValueError> {
    if setting.target == DISPLAY_MODE
        && let Some(view) = view_as_mode(value)
    {
        return Ok(NewValue::View(view));
    }
    match setting.target {
        Target::Core(pointer) => {
            let settings =
                with_core(&CoreSettings::default(), pointer, value).map_err(ValueError::Type)?;
            settings.check().map_err(ValueError::Rule)?;
            Ok(NewValue::Core(pointer, value.clone()))
        }
        Target::VoiceOutput => bool::deserialize(value)
            .map(NewValue::VoiceOutput)
            .map_err(ValueError::Type),
        Target::Appearance => Appearance::deserialize(value)
            .map(NewValue::Appearance)
            .map_err(ValueError::Type),
        Target::Profile => ModelProfileId::deserialize(value)
            .map(NewValue::Profile)
            .map_err(ValueError::Type),
        Target::Shortcut(action) => String::deserialize(value)
            .map(|keys| NewValue::Shortcut(action, keys))
            .map_err(ValueError::Type),
    }
}

/// The view the model means by a `displayMode` that is none: a small
/// model writes these by itself when asked for the small bubble or for a
/// larger window (ADR-0136).
fn view_as_mode(value: &Value) -> Option<HudView> {
    match value.as_str()? {
        "orb" => Some(HudView::Orb),
        "maximized" => Some(HudView::Fullscreen),
        _ => None,
    }
}

/// The `true` or `false` meant by the model's "on" or "off" (it writes them
/// for a setting turned on or off). Asked only once the setting refused the
/// text itself, so a setting that takes a text keeps it.
fn switch(value: &Value) -> Option<Value> {
    match value.as_str()? {
        "on" => Some(Value::Bool(true)),
        "off" => Some(Value::Bool(false)),
        _ => None,
    }
}

/// `settings` with the field at `pointer` (`/language`, `/voices/fr`) set to
/// `value`. A `null` voice removes the choice: the language's first voice
/// speaks again.
///
/// # Errors
///
/// When the value is not of the field's type.
pub(crate) fn with_core(
    settings: &CoreSettings,
    pointer: &str,
    value: &Value,
) -> Result<CoreSettings, serde_json::Error> {
    let mut json = serde_json::to_value(settings)?;
    if let Some((parent, field)) = pointer.rsplit_once('/')
        && let Some(Value::Object(fields)) = json.pointer_mut(parent)
    {
        if parent == "/voices" && value.is_null() {
            fields.remove(field);
        } else {
            fields.insert(field.to_owned(), value.clone());
        }
    }
    CoreSettings::deserialize(json)
}

/// Whether `call` is `settings.get` or `settings.set`.
pub(crate) fn is_settings_tool(call: &ToolCall) -> bool {
    is_set(call) || (call.plugin_id.as_str() == CORE_PLUGIN && call.tool == SETTINGS_GET)
}

/// Whether `call` is the core's `settings.set`.
pub(crate) fn is_set(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == SETTINGS_SET
}

/// What the user is told once `call`, a `settings.set`, has run; `None` for
/// any other call.
pub(crate) fn changed(call: &ToolCall, lang: Lang) -> Option<String> {
    if !is_set(call) {
        return None;
    }
    let change = change(&call.arguments).ok()?;
    // The model's profile changes once the answer ends.
    let later = matches!(change.value, NewValue::Profile(_));
    Some(wording::changed(lang, change.setting, &change.after, later))
}

/// Whether the user must approve `call` on a card, this time: a
/// `settings.set` of a setting about privacy, data sent online, or listening
/// and stopping (ADR-0055). `false` for any other call.
///
/// # Errors
///
/// Why a `settings.set` is refused outright ([`change`]).
pub(crate) fn needs_card(call: &ToolCall) -> Result<bool, String> {
    if !is_set(call) {
        return Ok(false);
    }
    change(&call.arguments).map(|change| change.setting.needs_card)
}

/// The two tools as the model sees them. Their arguments are parsed strictly
/// ([`GetArgs`], [`SetArgs`]), so the schemas leave `additionalProperties` out:
/// both are written in the system prompt, within its 2,500 tokens.
pub(crate) fn specs() -> [ToolSpec; 2] {
    let keys: Vec<&str> = SETTINGS.iter().map(|setting| setting.key).collect();
    [
        ToolSpec {
            name: SETTINGS_GET.to_owned(),
            description: "Read Jarvis's own settings, the values each one allows and the \
                          installed voices and microphones. Call it before settings.set, and \
                          when the user asks what you can change, such as your voice."
                .to_owned(),
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: SETTINGS_SET.to_owned(),
            description: "Change one of your settings, never permissions or plugins (user \
                          only). Call it when the user asks to change how you work: your voice \
                          on or off, the voice you speak with (voiceFr, voiceEn: one of \
                          settings.get), your window (displayMode: fullscreen takes the whole \
                          screen, borderless, windowed; not the orb), the theme, the thinking \
                          mode, the wake word, the language."
                .to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string", "enum": keys },
                    "value": { "description": "The new value, of the type settings.get gives." },
                },
                "required": ["key", "value"],
            }),
        },
    ]
}

/// Answers the settings' tools: the orchestrator.
#[async_trait]
pub(crate) trait SettingsControl: Send + Sync {
    /// The settings in use and what each allows, as the model reads them.
    async fn read(&self) -> String;

    /// The value of `setting` in use, as the tools write it.
    fn current(&self, setting: &Setting) -> Value;

    /// Applies `change`, asked during `turn_id`; says what happened, or why
    /// not. Takes an `Arc`: it runs to its end in a task of its own.
    async fn apply(self: Arc<Self>, turn_id: TurnId, change: Change) -> Result<String, String>;
}

/// Gives the agent loop what answers its settings' tools, made after it (the
/// orchestrator drives the loop). Weak, so neither keeps the other alive.
#[derive(Clone, Default)]
pub struct SettingsLink(Arc<OnceLock<Weak<dyn SettingsControl>>>);

impl std::fmt::Debug for SettingsLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsLink")
            .field("bound", &self.is_bound())
            .finish()
    }
}

impl SettingsLink {
    /// Binds the link, once: a second binding is ignored.
    pub(crate) fn bind(&self, control: Weak<dyn SettingsControl>) {
        if self.0.set(control).is_err() {
            tracing::warn!("the settings' tools are already answered");
        }
    }

    /// What answers the tools, while it is alive.
    fn control(&self) -> Option<Arc<dyn SettingsControl>> {
        self.0.get().and_then(Weak::upgrade)
    }

    /// Whether something answers the tools.
    pub(crate) fn is_bound(&self) -> bool {
        self.0.get().is_some()
    }
}

/// The value in use of what each `settings.set` of `calls` would change,
/// for the card. A call that changes nothing the model may change,
/// and a link nothing answers, give none.
pub(crate) fn current_values(
    link: &SettingsLink,
    calls: &[ToolCall],
) -> HashMap<ToolCallId, Value> {
    let Some(control) = link.control() else {
        return HashMap::new();
    };
    calls
        .iter()
        .filter(|call| is_set(call))
        .filter_map(|call| {
            let setting = change(&call.arguments).ok()?.setting;
            Some((call.id.clone(), control.current(setting)))
        })
        .collect()
}

/// How Jarvis's own window takes the screen, for the result of `ui.show`;
/// `None` when nothing answers `link`.
pub(crate) fn display_mode(link: &SettingsLink) -> Option<DisplayMode> {
    let setting = SETTINGS
        .iter()
        .find(|setting| setting.target == DISPLAY_MODE)?;
    DisplayMode::deserialize(link.control()?.current(setting)).ok()
}

/// Runs an allowed `settings.get` or `settings.set` through `link`.
///
/// A change runs in a task of its own: a turn cancelled while it applies
/// stops waiting for it, never leaves it half done.
///
/// # Errors
///
/// A reason the model can read.
pub(crate) async fn run(
    link: &SettingsLink,
    turn_id: &TurnId,
    call: &ToolCall,
) -> Result<String, String> {
    let control = link.control().ok_or("the settings cannot be reached")?;
    if call.tool == SETTINGS_GET {
        GetArgs::deserialize(&call.arguments)
            .map_err(|err| format!("settings.get takes no argument: {err}"))?;
        return Ok(control.read().await);
    }
    let change = change(&call.arguments)?;
    tokio::spawn(control.apply(turn_id.clone(), change).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "a change of the settings stopped");
            "the change stopped before its end".to_owned()
        })?
}

/// The global shortcuts, which the shell owns: `settings.set` changes their
/// keys as `shortcut.set` does.
#[async_trait]
pub trait ShortcutKeys: Send + Sync {
    /// Gives `action` the keys `keys`, once the system accepts them. The
    /// model asks: the stop shortcut's keys, registered or not, are never
    /// given to another shortcut.
    ///
    /// # Errors
    ///
    /// Why the keys are refused; the old ones stay.
    async fn set_keys(
        self: Arc<Self>,
        action: ShortcutAction,
        keys: String,
    ) -> Result<(), CommandError>;
}

#[cfg(test)]
mod tests;

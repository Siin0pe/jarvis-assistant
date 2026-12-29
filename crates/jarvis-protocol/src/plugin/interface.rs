//! What a plugin adds to the HUD (spec §6.4): widgets and the events they
//! see, the `[interface]` section (shortcuts, theme, radial menu).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::popup::PopupDecl;

/// `[front]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FrontSurface {
    /// Widgets mounted by the `WidgetHost`.
    #[serde(default)]
    pub widgets: Vec<Widget>,
    /// Popups the plugin may show beside the orb (`[[front.popups]]`):
    /// a plugin only shows the surfaces it declares.
    #[serde(default)]
    pub popups: Vec<PopupDecl>,
    /// The plugin's window (`[front.window]`): its icon in the full
    /// screen's bar of functions opens it, over the full screen, while the
    /// plugin is on.
    #[serde(default)]
    #[ts(optional)]
    pub window: Option<PluginWindow>,
}

/// A window whose content the plugin builds: its page, loaded in a
/// sandboxed frame of its own origin, with its own CSP. The page only runs
/// its own plugin's tools (`tool.run`, judged by the gate like any call) and
/// hears only their results and when its plugin's data may have changed
/// (ADR-0093).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginWindow {
    /// The page, relative to the plugin's folder, in a folder of its own
    /// (`window/index.html`): that folder is what the HUD serves, nothing
    /// above it.
    pub page: String,
}

impl PluginWindow {
    /// The folder of the page, served whole, and the page's path in it:
    /// `("window", "index.html")` for `window/index.html`. `None` for a page
    /// with no folder of its own.
    #[must_use]
    pub fn split(&self) -> Option<(&str, &str)> {
        self.page.rsplit_once('/')
    }
}

/// A Web Component shown in the HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Widget {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// JavaScript entry, relative to the plugin.
    pub entry: String,
    /// Where it is shown.
    pub slot: WidgetSlot,
    /// Core events forwarded to the widget through `postMessage`, filtered
    /// by [`event_scope`]: tool and permission events only for this plugin's
    /// own calls, conversation events only with the `conversation` right.
    #[serde(default)]
    pub events: Vec<String>,
    /// Commands the widget may send, among [`WIDGET_COMMANDS`]. The HUD's
    /// `WidgetHost` refuses any other, and stamps `pluginId` on `tool.run`
    /// itself: a widget only runs its own plugin's tools, and they go through
    /// the announcement and validation like any other call.
    #[serde(default)]
    pub commands: Vec<String>,
}

/// Commands a widget may be allowed to send.
pub const WIDGET_COMMANDS: &[&str] = &[
    "turn.submit",
    "turn.interrupt",
    "speech.stop",
    "listen.wake",
    "tool.run",
];

/// Who may see an event, for the widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventScope {
    /// No private content: states, telemetry.
    Public,
    /// Tool calls and cards: forwarded only when they concern the widget's
    /// own plugin (a plan when at least one of its calls is).
    OwnCalls,
    /// The user's requests and the answers: needs the `conversation` right.
    Conversation,
}

/// Scope of a core event type for widgets: `None` for an unknown type, for
/// `ui.show` and for `session.changed`, which are for the HUD only.
/// `upcoming.changed` carries the user's text and `weather.changed` their
/// city: both need the right to read the conversation, as a notice.
#[must_use]
pub fn event_scope(event_type: &str) -> Option<EventScope> {
    Some(match event_type {
        "turn.started" | "turn.delta" | "notice" | "notice.closed" | "upcoming.changed"
        | "weather.changed" | "listen.partial" => EventScope::Conversation,
        "tool.plan"
        | "popup.shown"
        | "popup.closed"
        | "tool.call"
        | "tool.progress"
        | "tool.result"
        | "permission.request"
        | "permission.decision" => EventScope::OwnCalls,
        "turn.ended" | "turn.first_word" | "turn.working" | "speech.state" | "speech.sentence"
        | "listen.state" | "listen.woke" | "telemetry.tick" | "plugin.state" | "model.health"
        | "profile.changed" | "voice.output" | "theme.changed" | "settings.changed"
        | "update.state" | "onboarding.state" | "voice.health" | "voice.level" | "voice.mode"
        | "shortcuts.state" | "models.state" | "modelsFolder.state" | "connection.state"
        | "connection.removed" => EventScope::Public,
        _ => return None,
    })
}

/// HUD slots open to widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum WidgetSlot {
    /// Left panel.
    #[serde(rename = "panel.left")]
    PanelLeft,
    /// Right panel.
    #[serde(rename = "panel.right")]
    PanelRight,
    /// Bottom dock.
    #[serde(rename = "dock.bottom")]
    DockBottom,
    /// Toast notification.
    #[serde(rename = "overlay.toast")]
    OverlayToast,
}

/// `[interface]` section: declarative data only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct InterfaceSurface {
    /// A theme the user may choose in the settings (`theme.select`), one at
    /// a time; keys among [`THEME_TOKENS`], values `#RRGGBB`. Tokens left
    /// out keep the Jarvis default.
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
    /// Entries added to the radial menu.
    #[serde(default)]
    pub radial: Vec<RadialEntry>,
    /// Global keyboard shortcuts, working in any application (EF-22: act on
    /// the selected text). The user can change or remove them; one already
    /// taken is skipped with a notice.
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
}

/// A global keyboard shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Shortcut {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// What it does, shown in the settings.
    pub label: String,
    /// Default keys: modifiers among `Ctrl`, `Alt`, `Shift`, `Super`, then
    /// one key (`A`–`Z`, `0`–`9`, `F1`–`F24`, `Space`), joined by `+`, for
    /// example `Ctrl+Shift+R`. One of `Ctrl`, `Alt` or `Super` is required,
    /// and `Ctrl+Alt` on a letter or a digit is refused (AltGr).
    pub keys: String,
    /// What it does, as a radial entry.
    pub action: RadialAction,
}

/// Theme tokens a plugin may set.
pub const THEME_TOKENS: &[&str] = &[
    "accent",
    "accent_text",
    "surface",
    "surface_text",
    "danger",
    "orb_idle",
    "orb_listening",
    "orb_thinking",
    "orb_speaking",
];

/// One entry of the radial menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RadialEntry {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// Text shown in the menu.
    pub label: String,
    /// What it does.
    pub action: RadialAction,
}

/// What a radial menu entry does. In TOML, `action = { prompt = "…" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RadialAction {
    /// Sends this request to Jarvis, as if typed (`turn.submit`).
    Prompt(String),
    /// Runs this tool of the plugin, without arguments (`tool.run`); it is
    /// announced and validated like any other call. Must be listed in
    /// `[engine] tools`.
    Tool(String),
    /// Opens this widget of the plugin.
    Widget(String),
}

#[cfg(test)]
mod tests {
    use super::{EventScope, WidgetSlot, event_scope};

    #[test]
    fn a_widget_slot_is_its_dotted_name() {
        let cases = [
            (WidgetSlot::PanelLeft, "panel.left"),
            (WidgetSlot::PanelRight, "panel.right"),
            (WidgetSlot::DockBottom, "dock.bottom"),
            (WidgetSlot::OverlayToast, "overlay.toast"),
        ];
        for (slot, name) in cases {
            assert_eq!(serde_json::to_value(slot).unwrap(), serde_json::json!(name));
        }
    }

    #[test]
    fn an_unknown_event_has_no_scope() {
        assert_eq!(event_scope("nonsense.event"), None);
        assert_eq!(event_scope("ui.show"), None);
        assert_eq!(event_scope("session.changed"), None);
        assert_eq!(event_scope("turn.delta"), Some(EventScope::Conversation));
        // Its title is the user's text.
        assert_eq!(
            event_scope("upcoming.changed"),
            Some(EventScope::Conversation)
        );
        // Its place is the user's city.
        assert_eq!(
            event_scope("weather.changed"),
            Some(EventScope::Conversation)
        );
        assert_eq!(event_scope("listen.state"), Some(EventScope::Public));
        assert_eq!(
            event_scope("listen.partial"),
            Some(EventScope::Conversation)
        );
    }
}

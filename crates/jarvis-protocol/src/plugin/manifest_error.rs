//! Why a manifest is refused, in words that say what to fix.

use super::manifest::{PLUGIN_API, PluginPermission};

/// What a manifest declares that two items of may not share a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateKind {
    /// A popup (`front.popups`).
    Popup,
    /// A widget (`front.widgets`).
    Widget,
    /// A radial menu entry (`interface.radial`).
    Radial,
    /// A shortcut (`interface.shortcuts`).
    Shortcut,
    /// A setting (`settings`).
    Setting,
    /// An MCP server (`engine.mcp`).
    Mcp,
    /// A tool (`engine.tools`).
    Tool,
    /// A plugin it needs (`plugin.requires`).
    Requirement,
}

impl DuplicateKind {
    /// The word an error message uses for the kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Popup => "popup",
            Self::Widget => "widget",
            Self::Radial => "radial",
            Self::Shortcut => "shortcut",
            Self::Setting => "setting",
            Self::Mcp => "mcp",
            Self::Tool => "tool",
            Self::Requirement => "requirement",
        }
    }
}

impl std::fmt::Display for DuplicateKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a manifest is refused.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// Not valid TOML, a missing field or an unknown field.
    #[error("invalid manifest: {0}")]
    Parse(#[from] toml::de::Error),
    /// Another API line than this build's.
    #[error("plugin API {found} is not supported (expected {PLUGIN_API})")]
    UnsupportedApi {
        /// API line of the manifest.
        found: String,
    },
    /// The id does not start with `jarvis.`.
    #[error("plugin id {0} must start with `jarvis.`")]
    BadId(String),
    /// A version that is not `MAJOR.MINOR.PATCH`.
    #[error("version {0} is not MAJOR.MINOR.PATCH")]
    BadVersion(String),
    /// A description left empty.
    #[error("plugin {0} needs a description")]
    NoDescription(String),
    /// A plugin that lists itself among the plugins it needs.
    #[error("plugin {0} cannot require itself")]
    RequiresItself(String),
    /// A plugin it needs whose id is not `jarvis.<name>`.
    #[error("required plugin {0} must be jarvis.<name>")]
    BadRequirement(String),
    /// A host that is not a lowercase DNS name, as `api.search.brave.com`.
    #[error("host {0:?} is not a lowercase DNS name")]
    BadHost(String),
    /// Hosts listed without the `network` permission.
    #[error("plugin {0} lists hosts without the network permission")]
    HostsWithoutNetwork(String),
    /// A binary or tool name with characters outside `[a-z0-9_-]` (`.` allowed in tool names).
    #[error("{field} {value} has forbidden characters")]
    BadName {
        /// Which field.
        field: &'static str,
        /// The value.
        value: String,
    },
    /// Turn hooks, which Jarvis does not call yet (ADR-0062).
    #[error("plugin {0} subscribes to turn hooks, which Jarvis does not call yet")]
    HooksNotCalled(String),
    /// The plugin contributes nothing: no section, or only empty ones.
    #[error("plugin {0} contributes nothing")]
    NoSurface(String),
    /// A widget asks for an event the core does not publish.
    #[error("unknown event {0}")]
    UnknownEvent(String),
    /// A path or identifier argument that is not a JSON pointer.
    #[error("argument {0} must be a JSON pointer such as /path")]
    BadPointer(String),
    /// A summary template whose braces do not hold a JSON pointer.
    #[error("summary {0:?}: write arguments as {{/pointer}}")]
    BadSummary(String),
    /// A receipt template left blank, or whose braces do not hold a JSON
    /// pointer.
    #[error("receipt {0:?}: write arguments as {{/pointer}}")]
    BadReceipt(String),
    /// A receipt on a tool that changes nothing: it has nothing to tell.
    #[error("tool {0} changes nothing and cannot have a receipt")]
    ReceiptWithoutChange(String),
    /// A tool that only reads (`access = "reads"` or `"readsShallow"`) and
    /// needs confirmation.
    #[error("tool {0} only reads and cannot need confirmation")]
    ReadOnlyConfirm(String),
    /// A tool that names the argument to confirm by (`confirmWhen`) but no
    /// reason to confirm (`confirm`).
    #[error("tool {0} says confirmWhen without confirm")]
    ConfirmWhenWithoutConfirm(String),
    /// A tool that changes nothing (`access = "changesNothing"`) and needs
    /// confirmation: it would be shown as a mere read.
    #[error("tool {0} changes nothing and cannot need confirmation")]
    ChangesNothingBeside(String),
    /// Two items of one kind of a manifest share a name.
    #[error("duplicate {kind} name {name}")]
    Duplicate {
        /// What the two are.
        kind: DuplicateKind,
        /// The repeated name.
        name: String,
    },
    /// A path is absolute or leaves the plugin folder.
    #[error("path {0} must stay inside the plugin folder")]
    BadPath(String),
    /// A window's page is not an HTML file in a folder of its own.
    #[error("window page {0} must be an .html file in a folder of the plugin")]
    BadWindowPage(String),
    /// A window with no icon in `[plugin]` to open it.
    #[error("a plugin with a window needs an icon in [plugin]")]
    WindowWithoutIcon,
    /// A widget command outside [`WIDGET_COMMANDS`](crate::WIDGET_COMMANDS).
    #[error("widgets may not send {0}")]
    ForbiddenCommand(String),
    /// A widget event that needs a right the plugin does not declare.
    #[error("event {event} needs the {permission:?} permission")]
    MissingPermission {
        /// The event.
        event: String,
        /// The right to declare.
        permission: PluginPermission,
    },
    /// A theme token outside [`THEME_TOKENS`](crate::THEME_TOKENS), or a
    /// value that is not `#RRGGBB`.
    #[error("theme token {name} = {value:?} is not allowed")]
    BadToken {
        /// Token name.
        name: String,
        /// Its value.
        value: String,
    },
    /// A radial entry points to a tool or widget the manifest does not declare.
    #[error("radial entry targets unknown {kind} {name}")]
    UnknownTarget {
        /// `tool` or `widget`.
        kind: &'static str,
        /// The target.
        name: String,
    },
    /// A label left empty.
    #[error("{0} needs a label")]
    EmptyLabel(String),
    /// A tool that is not `read_only` declares `slow`: its plan already
    /// says the step.
    #[error("tool {0} is slow but not read-only: its plan says the step")]
    SlowAnnounced(String),
    /// A tool that opens attached files and does not only read, or whose path
    /// is not one argument.
    #[error("tool {0} opens files: it must only read, with one argument for the path")]
    OpensMoreThanAFile(String),
    /// A tool that opens attached files without `untrustedOutput`: what a file
    /// holds comes from outside (ADR-0030).
    #[error("tool {0} opens files: it must declare untrustedOutput")]
    OpensAsTrusted(String),
    /// An extension that is not lowercase letters and digits.
    #[error("extension {0:?} is not lowercase letters and digits, without a dot")]
    BadExtension(String),
    /// A suggestion phrase that is empty, longer than
    /// [`SUGGESTION_MAX_CHARS`](crate::SUGGESTION_MAX_CHARS), or holds a control, invisible or
    /// line-separator character.
    #[error(
        "tool {0} suggestion must be 1 to 32 characters with no control, invisible or line-separator character"
    )]
    BadSuggestion(String),
    /// A setting whose options or default do not match its kind.
    #[error("setting {0}: options or default do not match its kind")]
    BadSetting(String),
    /// Keys that are not modifiers then one key, such as `Ctrl+Shift+R`.
    #[error("shortcut {0} is not modifiers then one key")]
    BadShortcut(String),
    /// A tool of a plugin not allowed to receive the user's words declares
    /// `hearsRequest` (ADR-0182, ADR-0184).
    #[error("plugin {plugin} tool {tool} may not declare hearsRequest")]
    HearsRequestReserved {
        /// The plugin id.
        plugin: String,
        /// The tool name.
        tool: String,
    },
    /// A tool that sets `pathLookup` without declaring any `paths`.
    #[error("tool {0} says pathLookup without paths")]
    PathLookupWithoutPaths(String),
    /// A tool that confirms a change and asks to resolve dictated folder names.
    #[error("tool {0} confirms a change and cannot use pathLookup = \"spokenFolders\"")]
    SpokenFoldersWithConfirm(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_names_its_kind_as_it_always_did() {
        for (kind, word) in [
            (DuplicateKind::Popup, "popup"),
            (DuplicateKind::Widget, "widget"),
            (DuplicateKind::Radial, "radial"),
            (DuplicateKind::Shortcut, "shortcut"),
            (DuplicateKind::Setting, "setting"),
            (DuplicateKind::Mcp, "mcp"),
            (DuplicateKind::Tool, "tool"),
            (DuplicateKind::Requirement, "requirement"),
        ] {
            let error = ManifestError::Duplicate {
                kind,
                name: "x".into(),
            };
            assert_eq!(error.to_string(), format!("duplicate {word} name x"));
        }
    }

    #[test]
    fn a_manifest_error_says_what_to_fix() {
        assert_eq!(
            ManifestError::UnsupportedApi { found: "2".into() }.to_string(),
            "plugin API 2 is not supported (expected 1)"
        );
        assert_eq!(
            ManifestError::BadId("websearch".into()).to_string(),
            "plugin id websearch must start with `jarvis.`"
        );
    }
}

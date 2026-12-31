//! Why a manifest is refused, in words that say what to fix.

use super::manifest::PLUGIN_API;

/// What a manifest declares that two items of may not share a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateKind {
    /// A setting (`settings`).
    Setting,
    /// An MCP server (`engine.mcp`).
    Mcp,
    /// A tool (`engine.tools`).
    Tool,
    /// A plugin it needs (`plugin.requires`).
    Requirement,
    /// A card field of a tool (`engine.tools.card`).
    CardField,
    /// An account a plugin declares (`accounts`).
    Account,
}

impl DuplicateKind {
    /// The word an error message uses for the kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Setting => "setting",
            Self::Mcp => "mcp",
            Self::Tool => "tool",
            Self::Requirement => "requirement",
            Self::CardField => "card field",
            Self::Account => "account",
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
    /// A manifest section or field Jarvis no longer reads (`interface`,
    /// `engine.hooks`, `engine.tools.liveData`, `front.popups` or
    /// `front.widgets`).
    #[error("plugin manifest declares {0}, which Jarvis no longer reads")]
    RetiredSurface(String),
    /// A permission Jarvis no longer grants (`mail`, `agenda` or `office`),
    /// with the access to declare instead.
    #[error("plugin permission {permission} is retired: declare {instead} instead")]
    RetiredPermission {
        /// The retired permission the manifest writes.
        permission: String,
        /// The access to declare instead.
        instead: &'static str,
    },
    /// The plugin contributes nothing: no section, or only empty ones.
    #[error("plugin {0} contributes nothing")]
    NoSurface(String),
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
    /// A receipt on a tool that does not change anything: it has nothing to
    /// tell.
    #[error("tool {0} does not change anything and cannot have a receipt")]
    ReceiptWithoutChange(String),
    /// A tool that only reads (`effect.changes = false`) and asks by default.
    #[error("tool {0} only reads and cannot need confirmation")]
    ReadOnlyConfirm(String),
    /// A tool that names the argument to confirm by (`confirmWhen`) but has
    /// an effect that never asks (`effect.ask = "never"`).
    #[error("tool {0} says confirmWhen without an effect that asks")]
    ConfirmWhenWithoutConfirm(String),
    /// A tool that changes something and says it reads one level only.
    #[error("tool {0} changes something and cannot be shallow")]
    ShallowChange(String),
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
    /// An icon that is not an SVG file named at the plugin's root.
    #[error("icon {0} must be the name of an .svg file of the plugin's folder")]
    BadIcon(String),
    /// A label left empty.
    #[error("{0} needs a label")]
    EmptyLabel(String),
    /// A tool that changes something declares `slow`: its plan already says
    /// the step.
    #[error("tool {0} is slow but changes something: its plan says the step")]
    SlowAnnounced(String),
    /// A tool that opens attached files and changes something, or whose path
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
    /// A tool of a plugin not allowed to receive the user's words declares
    /// `hearsRequest` (ADR-0182, ADR-0191).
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
    /// A tool that only reads and declares approval-card fields.
    #[error("tool {0} reads only and cannot declare card fields")]
    CardOnRead(String),
    /// A plugin that declares a line under the clock without the `notify`
    /// right.
    #[error("plugin {0} declares a home line without the notify permission")]
    LineWithoutNotify(String),
    /// A credit link that is not an https address.
    #[error("home credit url {0:?} must be an https address")]
    BadCreditUrl(String),
    /// A credit text left empty.
    #[error("home credit needs a text in each language")]
    EmptyCreditText,
    /// A text field of an approval card with a label: its value reads alone.
    #[error("tool {0} card text field cannot have a label")]
    CardTextWithLabel(String),
    /// A plugin that declares an account without the `network` right.
    #[error("plugin {0} declares an account without the network permission")]
    AccountWithoutNetwork(String),
    /// An account whose endpoint is not in the plugin's declared hosts.
    #[error("account {account} reaches {host}, which the plugin does not declare in hosts")]
    AccountHostNotDeclared {
        /// The account.
        account: String,
        /// The host it reaches.
        host: String,
    },
    /// An account whose id, label, client id or scopes are not valid.
    #[error("account {0} is not valid")]
    BadAccount(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_names_its_kind_as_it_always_did() {
        for (kind, word) in [
            (DuplicateKind::Setting, "setting"),
            (DuplicateKind::Mcp, "mcp"),
            (DuplicateKind::Tool, "tool"),
            (DuplicateKind::Requirement, "requirement"),
            (DuplicateKind::CardField, "card field"),
            (DuplicateKind::Account, "account"),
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

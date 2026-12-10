//! Validation of `jarvis-plugin.toml`: what the types cannot express.

use std::collections::HashSet;

// The manifest's own type, and the vocabulary of the sibling modules it
// checks: the manifest's `impl` block split by domain (AGENTS.md, « Split by
// dependency too »), importing the siblings that declare it, never its
// parent.
use super::core::CORE_PLUGIN;
use super::interface::{
    EventScope, InterfaceSurface, RadialAction, THEME_TOKENS, WIDGET_COMMANDS, event_scope,
};
use super::manifest::{EngineSurface, ManifestError, PLUGIN_API, PluginManifest, PluginPermission};
use super::settings::SettingKind;
use crate::event::EVENT_TYPES;

impl PluginManifest {
    /// Parses and validates a `jarvis-plugin.toml`.
    ///
    /// # Errors
    ///
    /// [`ManifestError::Parse`] for invalid TOML, a missing or an unknown
    /// field; otherwise the errors of [`PluginManifest::validate`].
    pub fn from_toml(text: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks what the types cannot express.
    ///
    /// # Errors
    ///
    /// The first rule the manifest breaks, as a [`ManifestError`]: API
    /// line, id, version, names, paths, events, widget commands, theme,
    /// radial entries, settings, tool policies, or a turn hook (ADR-0062).
    pub fn validate(&self) -> Result<(), ManifestError> {
        let meta = &self.plugin;
        if meta.api != PLUGIN_API {
            return Err(ManifestError::UnsupportedApi {
                found: meta.api.clone(),
            });
        }
        // The id becomes a folder name (`<données>/plugins/<id>/`).
        let bad_id = || ManifestError::BadId(meta.id.to_string());
        let name = meta
            .id
            .as_str()
            .strip_prefix("jarvis.")
            .ok_or_else(bad_id)?;
        if !is_slug(name) || meta.id.as_str() == CORE_PLUGIN {
            return Err(bad_id());
        }
        // The only label of the plugin's switch and chip (ENF-07).
        if meta.name.trim().is_empty() {
            return Err(ManifestError::EmptyLabel(meta.id.to_string()));
        }
        // Shown under the name in the settings (EF-11): never a blank line.
        if meta.description.trim().is_empty() {
            return Err(ManifestError::NoDescription(meta.id.to_string()));
        }
        if !meta.hosts.is_empty() && !meta.permissions.contains(&PluginPermission::Network) {
            return Err(ManifestError::HostsWithoutNetwork(meta.id.to_string()));
        }
        if let Some(bad) = meta.hosts.iter().find(|h| !is_host(h)) {
            return Err(ManifestError::BadHost(bad.clone()));
        }
        // SemVer 2.0.0, as Cargo reads it: no leading zero, no empty
        // identifier in the pre-release or build parts.
        if semver::Version::parse(&meta.version).is_err() {
            return Err(ManifestError::BadVersion(meta.version.clone()));
        }
        // Before the surfaces, so a hook alone is not told it contributes
        // nothing.
        self.refuse_hooks()?;
        let engine = self
            .engine
            .as_ref()
            .filter(|e| !e.mcp.is_empty() || e.skills.is_some());
        let front = self
            .front
            .as_ref()
            .filter(|f| !f.widgets.is_empty() || !f.popups.is_empty());
        let interface = self
            .interface
            .as_ref()
            .filter(|i| !i.tokens.is_empty() || !i.radial.is_empty() || !i.shortcuts.is_empty());
        // Settings alone are not a contribution.
        if engine.is_none() && front.is_none() && interface.is_none() {
            return Err(ManifestError::NoSurface(meta.id.to_string()));
        }
        if let Some(engine) = &self.engine {
            validate_engine(engine)?;
        }
        if let Some(front) = &self.front {
            unique("popup", front.popups.iter().map(|p| p.id.as_str()))?;
            for popup in &front.popups {
                name_check("popup", &popup.id, Dots::Refused)?;
            }
            unique("widget", front.widgets.iter().map(|w| w.id.as_str()))?;
            for widget in &front.widgets {
                name_check("widget", &widget.id, Dots::Refused)?;
                relative(&widget.entry)?;
                for event in &widget.events {
                    // `ui.show` has no scope: it is for the HUD only.
                    if !EVENT_TYPES.contains(&event.as_str()) || event_scope(event).is_none() {
                        return Err(ManifestError::UnknownEvent(event.clone()));
                    }
                    if event_scope(event) == Some(EventScope::Conversation)
                        && !meta.permissions.contains(&PluginPermission::Conversation)
                    {
                        return Err(ManifestError::MissingPermission {
                            event: event.clone(),
                            permission: PluginPermission::Conversation,
                        });
                    }
                }
                if let Some(bad) = widget
                    .commands
                    .iter()
                    .find(|c| !WIDGET_COMMANDS.contains(&c.as_str()))
                {
                    return Err(ManifestError::ForbiddenCommand(bad.clone()));
                }
            }
        }
        if let Some(interface) = &self.interface {
            self.validate_interface(interface)?;
        }
        self.validate_settings()
    }

    /// Nothing calls the turn hooks yet: a plugin must not believe it is
    /// told about the turns (JAR-207, ADR-0062).
    fn refuse_hooks(&self) -> Result<(), ManifestError> {
        if self.engine.as_ref().is_some_and(|e| !e.hooks.is_empty()) {
            return Err(ManifestError::HooksNotCalled(self.plugin.id.to_string()));
        }
        Ok(())
    }

    fn validate_interface(&self, interface: &InterfaceSurface) -> Result<(), ManifestError> {
        for (name, value) in &interface.tokens {
            if !THEME_TOKENS.contains(&name.as_str()) || !is_hex_color(value) {
                return Err(ManifestError::BadToken {
                    name: name.clone(),
                    value: value.clone(),
                });
            }
        }
        unique("radial", interface.radial.iter().map(|r| r.id.as_str()))?;
        unique(
            "shortcut",
            interface.shortcuts.iter().map(|s| s.id.as_str()),
        )?;
        for shortcut in &interface.shortcuts {
            if !is_shortcut(&shortcut.keys) {
                return Err(ManifestError::BadShortcut(shortcut.keys.clone()));
            }
        }
        let entries = interface
            .radial
            .iter()
            .map(|r| ("radial", &r.id, &r.label, &r.action))
            .chain(
                interface
                    .shortcuts
                    .iter()
                    .map(|s| ("shortcut", &s.id, &s.label, &s.action)),
            );
        for (what, id, label, action) in entries {
            name_check(what, id, Dots::Refused)?;
            if label.trim().is_empty() {
                return Err(ManifestError::EmptyLabel(id.clone()));
            }
            let (kind, name, known) = match action {
                RadialAction::Prompt(text) => {
                    if text.trim().is_empty() {
                        return Err(ManifestError::EmptyLabel(id.clone()));
                    }
                    continue;
                }
                RadialAction::Tool(tool) => (
                    "tool",
                    tool,
                    self.engine
                        .as_ref()
                        .is_some_and(|e| e.tools.iter().any(|t| &t.name == tool)),
                ),
                RadialAction::Widget(widget) => (
                    "widget",
                    widget,
                    self.front
                        .as_ref()
                        .is_some_and(|f| f.widgets.iter().any(|w| &w.id == widget)),
                ),
            };
            if !known {
                return Err(ManifestError::UnknownTarget {
                    kind,
                    name: name.clone(),
                });
            }
        }
        Ok(())
    }

    fn validate_settings(&self) -> Result<(), ManifestError> {
        unique("setting", self.settings.iter().map(|s| s.key.as_str()))?;
        for setting in &self.settings {
            name_check("setting", &setting.key, Dots::Refused)?;
            if setting.label.trim().is_empty() {
                return Err(ManifestError::EmptyLabel(setting.key.clone()));
            }
            let is_choice = setting.kind == SettingKind::Choice;
            let options_ok = is_choice != setting.options.is_empty();
            let default_ok = match (&setting.default, setting.kind) {
                (None, _) => true,
                (Some(_), SettingKind::Secret) => false,
                (Some(value), _) => value.fits(setting),
            };
            if !options_ok || !default_ok {
                return Err(ManifestError::BadSetting(setting.key.clone()));
            }
        }
        Ok(())
    }
}

/// The servers, the tools' policies and the skills folder.
fn validate_engine(engine: &EngineSurface) -> Result<(), ManifestError> {
    unique("mcp", engine.mcp.iter().map(|m| m.name.as_str()))?;
    unique("tool", engine.tools.iter().map(|t| t.name.as_str()))?;
    for server in &engine.mcp {
        name_check("mcp", &server.name, Dots::Refused)?;
        name_check("bin", &server.bin, Dots::Refused)?;
    }
    for tool in &engine.tools {
        name_check("tool", &tool.name, Dots::Allowed)?;
        if let Some(bad) = tool.paths.iter().find(|p| !p.starts_with('/')) {
            return Err(ManifestError::BadPointer(bad.clone()));
        }
        if let Some(pointer) = &tool.confirm_when
            && (tool.confirm.is_none() || !pointer.starts_with('/'))
        {
            return Err(ManifestError::BadPointer(pointer.clone()));
        }
        if let Some(pointer) = &tool.always_allow_by
            && !pointer.starts_with('/')
        {
            return Err(ManifestError::BadPointer(pointer.clone()));
        }
        // A label shown blank would be an activity row with no words.
        if let Some(label) = &tool.label
            && (label.en.trim().is_empty() || label.fr.trim().is_empty())
        {
            return Err(ManifestError::EmptyLabel(tool.name.clone()));
        }
        if tool.read_only && tool.confirm.is_some() {
            return Err(ManifestError::ReadOnlyConfirm(tool.name.clone()));
        }
        if let Some(summary) = &tool.summary
            && !is_template(summary)
        {
            return Err(ManifestError::BadSummary(summary.clone()));
        }
    }
    if let Some(skills) = &engine.skills {
        relative(skills)?;
    }
    Ok(())
}

/// Text with `{/pointer}` placeholders: braces balanced, never nested,
/// each holding a JSON pointer.
fn is_template(s: &str) -> bool {
    let mut rest = s;
    while let Some(open) = rest.find(['{', '}']) {
        if rest[open..].starts_with('}') {
            return false;
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return false;
        };
        let pointer = &after[..close];
        if !pointer.starts_with('/') || pointer.contains('{') {
            return false;
        }
        rest = &after[close + 1..];
    }
    true
}

/// The keys the shell can register, and only those (`shortcuts/keys.rs`,
/// `global-hotkey`'s spellings): a test of the shell compares the two.
fn is_shortcut(keys: &str) -> bool {
    let parts: Vec<&str> = keys.split('+').collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return false;
    };
    let mut seen = Vec::new();
    for modifier in modifiers {
        if !["Ctrl", "Alt", "Shift", "Super"].contains(modifier) || seen.contains(modifier) {
            return false;
        }
        seen.push(modifier);
    }
    // `F1` to `F24`, written without a leading zero.
    let function = key
        .strip_prefix('F')
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    let character = key.len() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let has = |modifier: &'static str| seen.contains(&modifier);
    // A key alone, or with Shift alone, would be taken from what is typed.
    let modified = has("Ctrl") || has("Alt") || has("Super");
    // Windows reads Ctrl+Alt on a character key as AltGr.
    let alt_gr = character && has("Ctrl") && has("Alt") && !has("Super");
    (character || function || *key == "Space") && modified && !alt_gr
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A host name as RFC 1123 (§2.1) writes it, in lowercase: dot-separated
/// labels of letters, digits and inner hyphens, 63 bytes each, 253 in all.
/// No scheme, port, path or IP literal: the settings show it as written.
/// A name whose last label is a number is read as an IPv4 address (WHATWG
/// URL, « ends in a number »: `127.1`, `0x7f000001`); IPv6 has colons.
fn is_host(s: &str) -> bool {
    let last = s.rsplit('.').next().unwrap_or(s);
    let number = match last.strip_prefix("0x") {
        Some(hex) => hex.bytes().all(|b| b.is_ascii_hexdigit()),
        None => !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()),
    };
    !number
        && s.len() <= 253
        && s.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Whether a name may be made of dotted parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dots {
    /// One slug: a binary, an id, a setting key.
    Refused,
    /// Slugs joined by `.`: a tool name such as `files.delete`.
    Allowed,
}

fn name_check(field: &'static str, value: &str, dots: Dots) -> Result<(), ManifestError> {
    let ok = value.split('.').all(is_slug) && (dots == Dots::Allowed || !value.contains('.'));
    if ok {
        Ok(())
    } else {
        Err(ManifestError::BadName {
            field,
            value: value.to_owned(),
        })
    }
}

fn unique<'a>(
    kind: &'static str,
    names: impl Iterator<Item = &'a str>,
) -> Result<(), ManifestError> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(ManifestError::Duplicate {
                kind,
                name: name.to_owned(),
            });
        }
    }
    Ok(())
}

/// A relative path with `/` separators that stays inside the plugin folder.
/// Checked on the text, so the result does not depend on the build platform.
fn relative(path: &str) -> Result<(), ManifestError> {
    let inside = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':'])
        && path.split('/').all(|segment| segment != "..");
    if inside {
        Ok(())
    } else {
        Err(ManifestError::BadPath(path.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n";

    fn manifest(
        engine: &str,
        front: &str,
        interface: &str,
    ) -> Result<PluginManifest, ManifestError> {
        PluginManifest::from_toml(&format!("{BASE}{engine}{front}{interface}"))
    }

    #[test]
    fn two_tools_of_one_name_are_refused() {
        let result = manifest(
            "[engine]\nskills = \"skills/\"\ntools = [{ name = \"x.do\" }, { name = \"x.do\" }]\n",
            "",
            "",
        );
        assert!(matches!(
            result,
            Err(ManifestError::Duplicate { kind: "tool", name }) if name == "x.do"
        ));
    }

    #[test]
    fn two_widgets_of_one_name_are_refused() {
        let result = manifest(
            "",
            "[front]\nwidgets = [{ id = \"w\", entry = \"a.js\", slot = \"panel.left\" }, { id = \"w\", entry = \"b.js\", slot = \"panel.right\" }]\n",
            "",
        );
        assert!(matches!(
            result,
            Err(ManifestError::Duplicate { kind: "widget", name }) if name == "w"
        ));
    }

    #[test]
    fn two_shortcuts_of_one_name_are_refused() {
        let result = manifest(
            "",
            "",
            "[interface]\nshortcuts = [{ id = \"s\", label = \"L\", keys = \"Ctrl+Shift+S\", action = { prompt = \"x\" } }, { id = \"s\", label = \"M\", keys = \"Ctrl+Shift+T\", action = { prompt = \"y\" } }]\n",
        );
        assert!(matches!(
            result,
            Err(ManifestError::Duplicate { kind: "shortcut", name }) if name == "s"
        ));
    }

    #[test]
    fn a_radial_id_is_one_slug() {
        let result = manifest(
            "",
            "",
            "[interface]\nradial = [{ id = \"a.b\", label = \"L\", action = { prompt = \"x\" } }]\n",
        );
        assert!(matches!(
            result,
            Err(ManifestError::BadName {
                field: "radial",
                ..
            })
        ));
    }

    #[test]
    fn a_setting_key_is_one_slug() {
        let result = PluginManifest::from_toml(&format!(
            "{BASE}[engine]\nskills = \"skills/\"\n[[settings]]\nkey = \"a.b\"\nlabel = \"L\"\nkind = \"text\"\n"
        ));
        assert!(matches!(
            result,
            Err(ManifestError::BadName {
                field: "setting",
                ..
            })
        ));
    }
}

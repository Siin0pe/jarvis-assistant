//! Validation of `jarvis-plugin.toml`: what the types cannot express. The
//! syntax of the strings it reads is `syntax`'s.

use std::collections::HashSet;

// The manifest's own type, and the vocabulary of the sibling modules it
// checks: the manifest's `impl` block split by domain (AGENTS.md, « Split by
// dependency too »), importing the siblings that declare it, never its
// parent.
use super::core::CORE_PLUGIN;
use super::interface::{
    EventScope, InterfaceSurface, PluginWindow, RadialAction, THEME_TOKENS, WIDGET_COMMANDS,
    event_scope,
};
use super::manifest::{
    EngineSurface, PLUGIN_API, PluginManifest, PluginPermission, SUGGESTION_MAX_CHARS, ToolPolicy,
};
use super::manifest_error::{DuplicateKind, ManifestError};
use super::rules::ToolRules;
use super::settings::SettingKind;
use crate::PermissionReason;
use crate::connection::is_invisible;
use crate::event::EVENT_TYPES;
use crate::ids::PluginId;
use crate::tool::Localized;

mod syntax;

use self::syntax::{
    Dots, is_hex_color, is_host, is_shortcut, is_slug, is_template, name_check, relative,
};

/// A window's page stays inside the plugin, is an HTML file, and sits in a
/// folder of its own: the HUD serves that folder, so a page at the plugin's
/// root would serve its manifest and skills with it.
fn window_page(window: &PluginWindow) -> Result<(), ManifestError> {
    relative(&window.page)?;
    match window.split() {
        // Lower case: the HUD serves `.html` as a page, nothing else.
        Some((folder, page))
            if !folder.is_empty()
                && std::path::Path::new(page)
                    .extension()
                    .is_some_and(|extension| extension == "html") =>
        {
            Ok(())
        }
        _ => Err(ManifestError::BadWindowPage(window.page.clone())),
    }
}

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
        // The id becomes a folder name (`<données>/plugin-data/<id>/`).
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
        if meta.name.values().any(|text| text.trim().is_empty()) {
            return Err(ManifestError::EmptyLabel(meta.id.to_string()));
        }
        // Shown under the name in the settings (EF-11): never a blank line.
        if meta.description.values().any(|text| text.trim().is_empty()) {
            return Err(ManifestError::NoDescription(meta.id.to_string()));
        }
        self.validate_requires()?;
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
            .filter(|f| !f.widgets.is_empty() || !f.popups.is_empty() || f.window.is_some());
        let interface = self
            .interface
            .as_ref()
            .filter(|i| !i.tokens.is_empty() || !i.radial.is_empty() || !i.shortcuts.is_empty());
        // Settings alone are not a contribution.
        if engine.is_none() && front.is_none() && interface.is_none() {
            return Err(ManifestError::NoSurface(meta.id.to_string()));
        }
        if let Some(engine) = &self.engine {
            validate_engine(&meta.id, engine)?;
        }
        if let Some(front) = &self.front {
            if let Some(window) = &front.window {
                window_page(window)?;
                if meta.icon.is_none() {
                    return Err(ManifestError::WindowWithoutIcon);
                }
            }
            unique(
                DuplicateKind::Popup,
                front.popups.iter().map(|p| p.id.as_str()),
            )?;
            for popup in &front.popups {
                name_check("popup", &popup.id, Dots::Refused)?;
            }
            unique(
                DuplicateKind::Widget,
                front.widgets.iter().map(|w| w.id.as_str()),
            )?;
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

    /// Each plugin it needs is named once, as `jarvis.<name>`, and is not
    /// itself. A cycle through several plugins is a fact of the set of
    /// plugins, refused by [`Requirements`](super::Requirements).
    fn validate_requires(&self) -> Result<(), ManifestError> {
        let meta = &self.plugin;
        unique(
            DuplicateKind::Requirement,
            meta.requires.iter().map(PluginId::as_str),
        )?;
        for required in &meta.requires {
            if required == &meta.id {
                return Err(ManifestError::RequiresItself(meta.id.to_string()));
            }
            let well_formed = required
                .as_str()
                .strip_prefix("jarvis.")
                .is_some_and(is_slug);
            if !well_formed || required.as_str() == CORE_PLUGIN {
                return Err(ManifestError::BadRequirement(required.to_string()));
            }
        }
        Ok(())
    }

    /// Nothing calls the turn hooks yet: a plugin must not believe it is
    /// told about the turns (ADR-0062).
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
        unique(
            DuplicateKind::Radial,
            interface.radial.iter().map(|r| r.id.as_str()),
        )?;
        unique(
            DuplicateKind::Shortcut,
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
        unique(
            DuplicateKind::Setting,
            self.settings.iter().map(|s| s.key.as_str()),
        )?;
        for setting in &self.settings {
            name_check("setting", &setting.key, Dots::Refused)?;
            if setting.label.values().any(|label| label.trim().is_empty()) {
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

/// Built-in plugins allowed to declare `hearsRequest` on their tools: they
/// receive what the user said in `_meta["jarvis/said"]` and may mark a
/// refused call unrun (ADR-0182, ADR-0191).
const HEARS_REQUEST_PLUGINS: &[&str] = &["jarvis.reminders"];

/// The servers, the tools' policies and the skills folder.
fn validate_engine(plugin_id: &PluginId, engine: &EngineSurface) -> Result<(), ManifestError> {
    unique(
        DuplicateKind::Mcp,
        engine.mcp.iter().map(|m| m.name.as_str()),
    )?;
    unique(
        DuplicateKind::Tool,
        engine.tools.iter().map(|t| t.name.as_str()),
    )?;
    for server in &engine.mcp {
        name_check("mcp", &server.name, Dots::Refused)?;
        name_check("bin", &server.bin, Dots::Refused)?;
    }
    for tool in &engine.tools {
        name_check("tool", &tool.name, Dots::Allowed)?;
        if tool.hears_request && !HEARS_REQUEST_PLUGINS.contains(&plugin_id.as_str()) {
            return Err(ManifestError::HearsRequestReserved {
                plugin: plugin_id.to_string(),
                tool: tool.name.clone(),
            });
        }
        if let Some(bad) = tool
            .paths
            .iter()
            .chain(&tool.ids)
            .find(|p| !p.starts_with('/'))
        {
            return Err(ManifestError::BadPointer(bad.clone()));
        }
        if let Some(pointer) = &tool.confirm_when
            && !pointer.starts_with('/')
        {
            return Err(ManifestError::BadPointer(pointer.clone()));
        }
        if let Some(pointer) = &tool.always_allow_by
            && !pointer.starts_with('/')
        {
            return Err(ManifestError::BadPointer(pointer.clone()));
        }
        if let Some(pointer) = &tool.content_by
            && !writable_by_the_gate(tool, pointer)
        {
            return Err(ManifestError::BadPointer(pointer.clone()));
        }
        // A label shown blank would be an activity row with no words.
        if let Some(label) = &tool.label
            && label.values().any(|text| text.trim().is_empty())
        {
            return Err(ManifestError::EmptyLabel(tool.name.clone()));
        }
        // A blank sentence would make the wait silent.
        if let Some(slow) = &tool.slow
            && slow.values().any(|text| text.trim().is_empty())
        {
            return Err(ManifestError::EmptyLabel(tool.name.clone()));
        }
        // The HUD sends the text its button shows: nothing blank, truncated,
        // broken over lines, drawn as nothing or reordering what is read.
        if let Some(suggestion) = &tool.suggestion {
            let valid = |text: &str| {
                !text.trim().is_empty()
                    && text.chars().count() <= SUGGESTION_MAX_CHARS
                    && !text.chars().any(|c| {
                        c.is_control() || is_invisible(c) || matches!(c, '\u{2028}' | '\u{2029}')
                    })
            };
            if !suggestion.values().all(valid) {
                return Err(ManifestError::BadSuggestion(tool.name.clone()));
            }
        }
        // What belongs to one kind of tool only (a confirmation, a wait
        // sentence) is checked by parsing the tool as the gate keeps it.
        ToolRules::check(tool)?;
        if let Some(bad) = tool.summary.as_ref().and_then(bad_template) {
            return Err(ManifestError::BadSummary(bad.to_owned()));
        }
        if let Some(bad) = tool.receipt.as_ref().and_then(bad_template) {
            return Err(ManifestError::BadReceipt(bad.to_owned()));
        }
    }
    if let Some(skills) = &engine.skills {
        relative(skills)?;
    }
    Ok(())
}

/// The first language of `text` that is blank or no template: each one is a
/// template of its own.
fn bad_template(text: &Localized) -> Option<&str> {
    text.values()
        .find(|text| text.trim().is_empty() || !is_template(text))
}

fn unique<'a>(
    kind: DuplicateKind,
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

/// Whether the gate may write the argument at `pointer` of `tool`
/// (`content_by`): one key, of a deletion with a path, that holds nothing else.
fn writable_by_the_gate(tool: &ToolPolicy, pointer: &String) -> bool {
    let one_key = pointer
        .strip_prefix('/')
        .is_some_and(|key| !key.is_empty() && !key.contains(['/', '~']));
    let deletes = tool.confirm.is_some_and(PermissionReason::deletes) && !tool.paths.is_empty();
    let taken = tool
        .paths
        .iter()
        .chain(&tool.ids)
        .chain(&tool.confirm_when)
        .chain(&tool.always_allow_by)
        .any(|other| other == pointer);
    one_key && deletes && !taken
}

#[cfg(test)]
mod tests {
    use super::{DuplicateKind, ManifestError, PluginManifest, SUGGESTION_MAX_CHARS};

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
            Err(ManifestError::Duplicate { kind: DuplicateKind::Tool, name }) if name == "x.do"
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
            Err(ManifestError::Duplicate { kind: DuplicateKind::Widget, name }) if name == "w"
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
            Err(ManifestError::Duplicate { kind: DuplicateKind::Shortcut, name }) if name == "s"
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
            "{BASE}[engine]\nskills = \"skills/\"\n[[settings]]\nkey = \"a.b\"\nlabel = {{ en = \"L\", fr = \"L\" }}\nkind = \"text\"\n"
        ));
        assert!(matches!(
            result,
            Err(ManifestError::BadName {
                field: "setting",
                ..
            })
        ));
    }

    #[test]
    fn a_setting_label_requires_english_and_refuses_blank_texts() {
        let labelled = |label: &str| {
            PluginManifest::from_toml(&format!(
                "{BASE}[engine]\nskills = \"skills/\"\n[[settings]]\nkey = \"k\"\nlabel = {label}\nkind = \"text\"\n"
            ))
        };
        assert!(labelled("{ en = \"Label\", fr = \"Libellé\" }").is_ok());
        assert!(labelled("{ en = \"Label\" }").is_ok());
        for blank in [
            "{ en = \" \", fr = \"Libellé\" }",
            "{ en = \"Label\", fr = \"\" }",
        ] {
            assert!(
                matches!(labelled(blank), Err(ManifestError::EmptyLabel(key)) if key == "k"),
                "{blank}"
            );
        }
        assert!(matches!(
            labelled("\"Label\""),
            Err(ManifestError::Parse(_))
        ));
        assert!(matches!(
            labelled("{ fr = \"Libellé\" }"),
            Err(ManifestError::Parse(_))
        ));
    }

    #[test]
    fn a_suggestion_is_a_short_phrase_in_both_languages() {
        let valid = |en: &str, fr: &str| {
            manifest(
                &format!(
                    "[engine]\nskills = \"skills/\"\ntools = [{{ name = \"x.do\", suggestion = {{ en = \"{en}\", fr = \"{fr}\" }} }}]\n"
                ),
                "",
                "",
            )
        };
        assert!(valid("What time is it?", "Quelle heure est-il ?").is_ok());
        let long_en = "a".repeat(SUGGESTION_MAX_CHARS);
        let long_fr = "é".repeat(SUGGESTION_MAX_CHARS);
        assert!(valid(&long_en, &long_fr).is_ok());
        let too_long_en = "a".repeat(SUGGESTION_MAX_CHARS + 1);
        let too_long_fr = "é".repeat(SUGGESTION_MAX_CHARS + 1);
        for (en, fr) in [
            ("", "Quelle heure est-il ?"),
            ("What time is it?", "   "),
            (too_long_en.as_str(), "Quelle heure est-il ?"),
            ("What time is it?", too_long_fr.as_str()),
            // TOML escapes, read by the parser as the characters themselves.
            ("What time\\nis it?", "Quelle heure est-il ?"),
            ("What time is it?", "Quelle heure\\t est-il ?"),
            ("\\u200B", "Quelle heure est-il ?"),
            ("What time is it?", "Quelle heure \\u202E est-il ?"),
            ("What time\\u2028is it?", "Quelle heure est-il ?"),
        ] {
            assert!(
                matches!(valid(en, fr), Err(ManifestError::BadSuggestion(name)) if name == "x.do"),
                "{en:?} / {fr:?}"
            );
        }
    }
}

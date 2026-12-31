//! Validation of `jarvis-plugin.toml`: what the types cannot express. The
//! syntax of the strings it reads is `syntax`'s.

use std::collections::HashSet;

// The manifest's own type, and the vocabulary of the sibling modules it
// checks: the manifest's `impl` block split by domain (AGENTS.md, « Split by
// dependency too »), importing the siblings that declare it, never its
// parent.
use super::core::CORE_PLUGIN;
use super::interface::{HomeSurface, PluginWindow};
use super::manifest::{
    EngineSurface, PLUGIN_API, PluginManifest, PluginPermission, SUGGESTION_MAX_CHARS, ToolPolicy,
};
use super::manifest_error::{DuplicateKind, ManifestError};
use super::rules::ToolRules;
use super::settings::SettingKind;
use crate::connection::is_invisible;
use crate::ids::PluginId;
use crate::tool::Localized;

mod syntax;

use self::syntax::{Dots, is_host, is_slug, is_template, name_check, relative};

/// A section or field of the manifest that Jarvis no longer reads: refused
/// with its path, so a plugin author sees what to remove.
fn retired_surface(table: &toml::Table) -> Option<&'static str> {
    if table.contains_key("interface") {
        return Some("interface");
    }
    if let Some(toml::Value::Table(engine)) = table.get("engine") {
        if engine.contains_key("hooks") {
            return Some("engine.hooks");
        }
        if let Some(toml::Value::Array(tools)) = engine.get("tools")
            && tools.iter().any(|tool| tool.get("liveData").is_some())
        {
            return Some("engine.tools.liveData");
        }
    }
    if let Some(toml::Value::Table(front)) = table.get("front") {
        for (key, surface) in [("popups", "front.popups"), ("widgets", "front.widgets")] {
            if front.contains_key(key) {
                return Some(surface);
            }
        }
    }
    None
}

/// A permission Jarvis no longer grants, with the technical access to
/// declare instead, so a plugin author knows what to write.
fn retired_permission(table: &toml::Table) -> Option<(&'static str, &'static str)> {
    let plugin = table.get("plugin")?.as_table()?;
    let permissions = plugin.get("permissions")?.as_array()?;
    for value in permissions {
        let Some(name) = value.as_str() else {
            continue;
        };
        match name {
            "mail" => return Some(("mail", "network with its hosts")),
            "agenda" => return Some(("agenda", "network with its hosts")),
            "office" => return Some(("office", "files")),
            _ => {}
        }
    }
    None
}

/// An icon is an SVG file at the plugin's root, named and not reached by a
/// path.
fn icon_file(name: &str) -> Result<(), ManifestError> {
    let named = name
        .strip_suffix(".svg")
        .is_some_and(|stem| !stem.is_empty() && !stem.starts_with('.'));
    if named && !name.contains(['/', '\\', ':']) {
        Ok(())
    } else {
        Err(ManifestError::BadIcon(name.to_owned()))
    }
}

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
    /// [`ManifestError::RetiredSurface`] for a section or field Jarvis no
    /// longer reads, [`ManifestError::RetiredPermission`] for a permission it
    /// no longer grants, [`ManifestError::Parse`] for invalid TOML, a missing
    /// or an unknown field; otherwise the errors of
    /// [`PluginManifest::validate`].
    pub fn from_toml(text: &str) -> Result<Self, ManifestError> {
        let table: toml::Table = toml::from_str(text)?;
        if let Some(surface) = retired_surface(&table) {
            return Err(ManifestError::RetiredSurface(surface.to_owned()));
        }
        if let Some((permission, instead)) = retired_permission(&table) {
            return Err(ManifestError::RetiredPermission {
                permission: permission.to_owned(),
                instead,
            });
        }
        let manifest: Self = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks what the types cannot express.
    ///
    /// # Errors
    ///
    /// The first rule the manifest breaks, as a [`ManifestError`]: API
    /// line, id, version, names, paths, settings or tool policies.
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
        self.validate_accounts()?;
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
        let engine = self
            .engine
            .as_ref()
            .filter(|e| !e.mcp.is_empty() || e.skills.is_some());
        let front = self.front.as_ref().filter(|f| f.window.is_some());
        let home = self
            .home
            .as_ref()
            .filter(|h| h.line || h.credit.is_some() || h.read.is_some());
        // Settings alone are not a contribution.
        if engine.is_none() && front.is_none() && home.is_none() {
            return Err(ManifestError::NoSurface(meta.id.to_string()));
        }
        if let Some(home) = &self.home {
            validate_home(&meta.id, home, &meta.permissions)?;
        }
        if let Some(engine) = &self.engine {
            validate_engine(&meta.id, engine)?;
        }
        if let Some(front) = &self.front
            && let Some(window) = &front.window
        {
            window_page(window)?;
            if meta.icon.is_none() {
                return Err(ManifestError::WindowWithoutIcon);
            }
        }
        if let Some(icon) = &meta.icon {
            icon_file(icon)?;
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

    /// Each account a plugin declares: a slug, a label, the network right,
    /// its endpoints in the declared hosts, a public client and its scopes.
    fn validate_accounts(&self) -> Result<(), ManifestError> {
        let meta = &self.plugin;
        unique(
            DuplicateKind::Account,
            self.accounts.iter().map(|account| account.id.as_str()),
        )?;
        for account in &self.accounts {
            if !is_slug(account.id.as_str())
                || account.name.values().any(|text| text.trim().is_empty())
            {
                return Err(ManifestError::BadAccount(account.id.to_string()));
            }
            if !meta.permissions.contains(&PluginPermission::Network) {
                return Err(ManifestError::AccountWithoutNetwork(meta.id.to_string()));
            }
            for url in [&account.authorization_url, &account.token_url] {
                let host = url::Url::parse(url.as_str())
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_owned))
                    .unwrap_or_default();
                if !meta.hosts.is_empty() && !meta.hosts.contains(&host) {
                    return Err(ManifestError::AccountHostNotDeclared {
                        account: account.id.to_string(),
                        host,
                    });
                }
            }
            if account.client_id.is_empty()
                || account
                    .client_id
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace())
                || account
                    .authorization_parameters
                    .iter()
                    .any(|(name, value)| {
                        name.is_empty()
                            || !name
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
                            || value.is_empty()
                            || value.len() > 256
                            || value.chars().any(char::is_control)
                    })
                || account.scopes.is_empty()
                || account.scopes.iter().any(|scope| {
                    scope.is_empty()
                        || !scope
                            .chars()
                            .all(|c| matches!(c as u32, 0x21 | 0x23..=0x5B | 0x5D..=0x7E))
                })
            {
                return Err(ManifestError::BadAccount(account.id.to_string()));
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

/// The line and credit a plugin declares under the clock: its line needs
/// the `notify` right, and a credit is an https address with a text in each
/// language.
fn validate_home(
    plugin: &PluginId,
    home: &HomeSurface,
    permissions: &[PluginPermission],
) -> Result<(), ManifestError> {
    if home.line && !permissions.contains(&PluginPermission::Notify) {
        return Err(ManifestError::LineWithoutNotify(plugin.to_string()));
    }
    if let Some(read) = &home.read {
        name_check("home.read tool", &read.tool, Dots::Allowed)?;
    }
    if let Some(credit) = &home.credit {
        if credit.text.values().any(|text| text.trim().is_empty()) {
            return Err(ManifestError::EmptyCreditText);
        }
        let https = url::Url::parse(&credit.url).is_ok_and(|url| {
            url.scheme() == "https"
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        });
        if !https {
            return Err(ManifestError::BadCreditUrl(credit.url.clone()));
        }
    }
    Ok(())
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
    let deletes = tool.effect.deletes() && !tool.paths.is_empty();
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

    fn manifest(engine: &str) -> Result<PluginManifest, ManifestError> {
        PluginManifest::from_toml(&format!("{BASE}{engine}"))
    }

    #[test]
    fn two_tools_of_one_name_are_refused() {
        let result = manifest(
            "[engine]\nskills = \"skills/\"\ntools = [{ name = \"x.do\" }, { name = \"x.do\" }]\n",
        );
        assert!(matches!(
            result,
            Err(ManifestError::Duplicate { kind: DuplicateKind::Tool, name }) if name == "x.do"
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
            manifest(&format!(
                "[engine]\nskills = \"skills/\"\ntools = [{{ name = \"x.do\", suggestion = {{ en = \"{en}\", fr = \"{fr}\" }} }}]\n"
            ))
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

    #[test]
    fn a_home_read_names_its_tool_and_refuses_unknown_fields() {
        let read = format!(
            "{BASE}[home]\nread = {{ tool = \"list_events\", arguments = {{ orderBy = \"startTime\" }} }}\n"
        );
        let ok = PluginManifest::from_toml(&read);
        assert!(ok.is_ok(), "{ok:?}");
        let bad_name = read.replace("list_events", "list events");
        assert!(matches!(
            PluginManifest::from_toml(&bad_name),
            Err(ManifestError::BadName {
                field: "home.read tool",
                ..
            })
        ));
        let unknown = read.replace("arguments", "extra");
        assert!(matches!(
            PluginManifest::from_toml(&unknown),
            Err(ManifestError::Parse(_))
        ));
    }

    #[test]
    fn a_home_line_needs_notify_and_a_credit_is_https() {
        let with = |home: &str| PluginManifest::from_toml(&format!("{BASE}{home}"));
        assert!(
            with("[home]\nline = true\n[home.credit]\ntext = { en = \"Data: Open-Meteo\", fr = \"Données : Open-Meteo\" }\nurl = \"https://open-meteo.com/\"\n").is_err(),
            "no notify right"
        );
        let notified = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\npermissions = [\"notify\"]\n[home]\nline = true\n[home.credit]\ntext = { en = \"Data: Open-Meteo\", fr = \"Données : Open-Meteo\" }\nurl = \"{url}\"\n";
        let ok = PluginManifest::from_toml(&notified.replace("{url}", "https://open-meteo.com/"));
        assert!(ok.is_ok(), "{ok:?}");
        for bad in [
            "http://open-meteo.com/",
            "ftp://open-meteo.com/",
            "https://user:secret@open-meteo.com/",
            "not a url",
        ] {
            assert!(
                matches!(
                    PluginManifest::from_toml(&notified.replace("{url}", bad)),
                    Err(ManifestError::BadCreditUrl(_))
                ),
                "{bad}"
            );
        }
        let blank = notified
            .replace("{url}", "https://open-meteo.com/")
            .replace("\"Données : Open-Meteo\"", "\" \"");
        assert!(matches!(
            PluginManifest::from_toml(&blank),
            Err(ManifestError::EmptyCreditText)
        ));
        let unknown = format!("{BASE}[home]\nline = true\nextra = 1\n");
        assert!(matches!(
            with(&unknown[BASE.len()..]),
            Err(ManifestError::Parse(_))
        ));
    }
}

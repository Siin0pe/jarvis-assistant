//! Skills: Markdown files a plugin ships in its `skills/` folder. The system
//! prompt lists them by name with one line each; the model reads one with
//! the core tool `load_skill` when it needs it (spec §6.2).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use jarvis_protocol::{PluginId, ToolCall, ToolContent, ToolResult};
use serde::Deserialize;
use serde_json::{Value, json};

use super::calls::error_result;

/// Name of the core tool that returns a skill.
pub(crate) const LOAD_SKILL: &str = "load_skill";

/// One skill: its name, its first line, its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    pub(crate) name: String,
    pub(crate) summary: String,
    path: PathBuf,
}

/// The skills of the enabled plugins.
#[derive(Debug, Default)]
pub(crate) struct Skills {
    by_plugin: BTreeMap<PluginId, Vec<Skill>>,
}

impl Skills {
    /// Sets the skills of `plugin`, replacing its previous ones.
    pub(crate) fn set(&mut self, plugin: &PluginId, skills: Vec<Skill>) {
        self.by_plugin.insert(plugin.clone(), skills);
    }

    /// Forgets the skills of `plugin`.
    pub(crate) fn remove(&mut self, plugin: &PluginId) {
        self.by_plugin.remove(plugin);
    }

    /// Every skill, sorted by plugin then name.
    pub(crate) fn list(&self) -> Vec<Skill> {
        self.by_plugin.values().flatten().cloned().collect()
    }

    /// The file of the skill called `name`.
    pub(crate) fn path(&self, name: &str) -> Option<PathBuf> {
        self.by_plugin
            .values()
            .flatten()
            .find(|skill| skill.name == name)
            .map(|skill| skill.path.clone())
    }
}

/// Reads the `.md` files of `dir`, sorted by name. Done before taking any
/// lock: a turn never waits for files being read. A file that cannot be
/// read is skipped with a warning.
pub(crate) async fn read_skills(dir: &Path) -> std::io::Result<Vec<Skill>> {
    let mut entries = tokio::fs::read_dir(dir).await?;
    let mut skills = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        match tokio::fs::read_to_string(&path).await {
            Ok(text) => skills.push(Skill {
                name: name.to_owned(),
                summary: first_line(&text),
                path: path.clone(),
            }),
            Err(err) => tracing::warn!(skill = name, error = %err, "cannot read a skill"),
        }
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

/// The skill's first non-empty line, without Markdown heading marks.
fn first_line(text: &str) -> String {
    text.lines()
        .map(|line| line.trim().trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// Runs `load_skill`: returns the Markdown of the skill the call names. The
/// lock is held only to find the file, never while reading it.
pub(crate) async fn load(skills: &RwLock<Skills>, call: &ToolCall) -> ToolResult {
    let args: LoadSkillArgs = match serde_json::from_value(call.arguments.clone()) {
        Ok(args) => args,
        Err(err) => return error_result(&call.id, &format!("bad arguments: {err}")),
    };
    let path = skills
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .path(&args.name);
    let Some(path) = path else {
        return error_result(&call.id, &format!("no skill called {:?}", args.name));
    };
    match tokio::fs::read_to_string(&path).await {
        Ok(text) => ToolResult {
            call_id: call.id.clone(),
            content: vec![ToolContent::Text { text }],
            is_error: false,
            undo: None,
        },
        Err(err) => error_result(&call.id, &format!("cannot read the skill: {err}")),
    }
}

/// The arguments of `load_skill`, parsed strictly: the model's output is
/// untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadSkillArgs {
    name: String,
}

/// The JSON schema of `load_skill`, for the model.
pub(crate) fn load_skill_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "name": { "type": "string", "description": "The skill's name." } },
        "required": ["name"],
        "additionalProperties": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lists_the_markdown_files_of_a_plugin() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mails.md"), "# Écrire un mail\n\nTon poli.").unwrap();
        std::fs::write(dir.path().join("word.md"), "\n\nModifier un document Word").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "pas un skill").unwrap();

        let mut skills = Skills::default();
        let plugin = PluginId::new("jarvis.office");
        skills.set(&plugin, read_skills(dir.path()).await.unwrap());

        let listed = skills.list();
        assert_eq!(listed.len(), 2);
        assert_eq!(
            (listed[0].name.as_str(), listed[0].summary.as_str()),
            ("mails", "Écrire un mail")
        );
        assert_eq!(listed[1].summary, "Modifier un document Word");
        assert_eq!(skills.path("word"), Some(dir.path().join("word.md")));
        assert_eq!(skills.path("notes"), None);

        skills.remove(&plugin);
        assert_eq!(skills.list(), []);
    }

    #[test]
    fn load_skill_arguments_are_strict() {
        assert!(serde_json::from_str::<LoadSkillArgs>(r#"{"name":"word"}"#).is_ok());
        assert!(serde_json::from_str::<LoadSkillArgs>(r#"{"name":"word","x":1}"#).is_err());
        assert!(serde_json::from_str::<LoadSkillArgs>("{}").is_err());
    }
}

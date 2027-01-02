//! Skills: Markdown files a plugin ships in its `skills/` folder. The
//! application reads them and gives them as [`SkillDoc`]s when the plugin
//! is enabled; the core keeps them in memory and reads no file (ADR-0235).
//! The system prompt lists them by name with one line each; the model reads
//! one with the core tool `load_skill` when it needs it (spec §6.2).

use std::collections::BTreeMap;

use jarvis_protocol::{CoreToolName, PluginId, SkillDoc, ToolCall, ToolResult};
use parking_lot::RwLock;
use serde::Deserialize;
use serde_json::{Value, json};

use super::calls::{error_result, text_result};

/// Name of the core tool that returns a skill.
pub(crate) const LOAD_SKILL: &str = CoreToolName::LoadSkill.as_str();

/// What the system prompt shows of a skill: its name and its first line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillEntry {
    pub(crate) name: String,
    pub(crate) summary: String,
}

/// One skill: its entry, and its text for `load_skill`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Skill {
    entry: SkillEntry,
    text: String,
}

/// The skills of the enabled plugins.
#[derive(Debug, Default)]
pub(crate) struct Skills {
    by_plugin: BTreeMap<PluginId, Vec<Skill>>,
}

impl Skills {
    /// Sets the skills of `plugin`, replacing its previous ones.
    pub(crate) fn set(&mut self, plugin: &PluginId, skills: Vec<Skill>) {
        // A copy: the map's key outlives the registration.
        self.by_plugin.insert(plugin.clone(), skills);
    }

    /// Forgets the skills of `plugin`.
    pub(crate) fn remove(&mut self, plugin: &PluginId) {
        self.by_plugin.remove(plugin);
    }

    /// The entry of every skill, sorted by plugin then name: what the prompt
    /// needs at each turn, without copying the texts.
    pub(crate) fn list(&self) -> Vec<SkillEntry> {
        self.by_plugin
            .values()
            .flatten()
            .map(|skill| skill.entry.clone())
            .collect()
    }

    /// The text of the skill called `name`.
    fn text(&self, name: &str) -> Option<&str> {
        self.by_plugin
            .values()
            .flatten()
            .find(|skill| skill.entry.name == name)
            .map(|skill| skill.text.as_str())
    }
}

/// The skills of one plugin, sorted by name.
///
/// # Errors
///
/// Why, for a skill with no text: the plugin is refused whole rather than
/// run without one of its skills (`AGENTS.md`).
pub(crate) fn from_docs(docs: Vec<SkillDoc>) -> Result<Vec<Skill>, String> {
    let mut skills = docs
        .into_iter()
        .map(|doc| {
            let summary =
                first_line(&doc.text).ok_or_else(|| format!("the skill {} is empty", doc.name))?;
            Ok(Skill {
                entry: SkillEntry {
                    name: doc.name,
                    summary,
                },
                text: doc.text,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    skills.sort_by(|a, b| a.entry.name.cmp(&b.entry.name));
    Ok(skills)
}

/// The skill's first non-empty line, without Markdown heading marks;
/// `None` when it has no text.
fn first_line(text: &str) -> Option<String> {
    text.lines()
        .map(|line| line.trim().trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Runs `load_skill`: returns the Markdown of the skill the call names, from
/// memory.
pub(crate) fn load(skills: &RwLock<Skills>, call: &ToolCall) -> ToolResult {
    let args: LoadSkillArgs = match LoadSkillArgs::deserialize(&call.arguments) {
        Ok(args) => args,
        Err(err) => return error_result(&call.id, format!("bad arguments: {err}")),
    };
    match skills.read().text(&args.name) {
        Some(text) => text_result(&call.id, text.to_owned()),
        None => error_result(&call.id, format!("no skill called {:?}", args.name)),
    }
}

/// The arguments of `load_skill`, parsed strictly: the model's output is
/// untrusted (ADR-0239).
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
    use jarvis_protocol::{ToolCallId, ToolContent, ToolOutcome};
    use serde_json::json;

    use super::{
        LOAD_SKILL, LoadSkillArgs, PluginId, RwLock, SkillDoc, Skills, ToolCall, Value, from_docs,
        load,
    };

    fn doc(name: &str, text: &str) -> SkillDoc {
        SkillDoc {
            name: name.to_owned(),
            text: text.to_owned(),
        }
    }

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("t1.1"),
            plugin_id: PluginId::new("jarvis.office"),
            tool: LOAD_SKILL.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn load_returns_the_skill_the_call_names() {
        let skills = RwLock::new(Skills::default());
        let plugin = PluginId::new("jarvis.office");
        skills.write().set(
            &plugin,
            from_docs(vec![doc("mails", "# Écrire un mail\n\nTon poli.")]).unwrap(),
        );
        let read = load(&skills, &call(json!({ "name": "mails" })));
        assert_eq!(read.outcome, ToolOutcome::Done);
        assert_eq!(
            read.content,
            [ToolContent::Text {
                text: "# Écrire un mail\n\nTon poli.".to_owned()
            }]
        );
    }

    #[test]
    fn load_refuses_an_unknown_skill_by_name() {
        let skills = RwLock::new(Skills::default());
        let read = load(&skills, &call(json!({ "name": "mails" })));
        assert_eq!(read.outcome, ToolOutcome::Failed);
        assert_eq!(
            read.content,
            [ToolContent::Text {
                text: "no skill called \"mails\"".to_owned()
            }]
        );
    }

    #[test]
    fn load_refuses_arguments_that_are_not_a_name() {
        let skills = RwLock::new(Skills::default());
        for arguments in [json!({}), json!({ "name": "mails", "x": 1 })] {
            let read = load(&skills, &call(arguments));
            assert_eq!(read.outcome, ToolOutcome::Failed);
            let ToolContent::Text { text } = &read.content[0] else {
                panic!("text expected");
            };
            assert!(text.starts_with("bad arguments: "), "{text}");
        }
    }

    #[test]
    fn lists_a_plugins_skills_by_name_with_their_first_line() {
        let mut skills = Skills::default();
        let plugin = PluginId::new("jarvis.office");
        let docs = vec![
            doc("word", "\n\nModifier un document Word"),
            doc("mails", "# Écrire un mail\n\nTon poli."),
        ];
        skills.set(&plugin, from_docs(docs).unwrap());

        let listed = skills.list();
        assert_eq!(listed.len(), 2);
        assert_eq!(
            (listed[0].name.as_str(), listed[0].summary.as_str()),
            ("mails", "Écrire un mail")
        );
        assert_eq!(listed[1].summary, "Modifier un document Word");
        assert_eq!(skills.text("mails"), Some("# Écrire un mail\n\nTon poli."));
        assert_eq!(skills.text("notes"), None);

        skills.remove(&plugin);
        assert_eq!(skills.list(), []);
    }

    #[test]
    fn lists_every_plugins_skills_by_plugin_then_name() {
        let mut skills = Skills::default();
        let second = PluginId::new("b.plugin");
        let first = PluginId::new("a.plugin");
        skills.set(
            &second,
            from_docs(vec![doc("z", "Z"), doc("a", "A")]).unwrap(),
        );
        skills.set(&first, from_docs(vec![doc("m", "M")]).unwrap());
        let listed = skills.list();
        let names: Vec<&str> = listed.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["m", "a", "z"]);
    }

    #[test]
    fn an_empty_skill_refuses_the_whole_plugin() {
        let err = from_docs(vec![doc("mails", "Ton poli."), doc("word", " \n\n# \n")]).unwrap_err();
        assert!(err.contains("word"), "{err}");
    }

    #[test]
    fn load_skill_arguments_are_strict() {
        assert!(serde_json::from_str::<LoadSkillArgs>(r#"{"name":"word"}"#).is_ok());
        assert!(serde_json::from_str::<LoadSkillArgs>(r#"{"name":"word","x":1}"#).is_err());
        assert!(serde_json::from_str::<LoadSkillArgs>("{}").is_err());
    }
}

//! Cards for Google Drive changes (ADR-0145): one clear sentence per tool
//! (`create_file`, `copy_file`, `update_file`, `share_file`, `trash_file`),
//! naming the file from the title Google gave and never showing a raw
//! `fileId`.

use std::collections::HashMap;

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};
use serde_json::{Map, Value};

/// The arguments each Drive lookup tool's card can describe (ADR-0145).
fn allowed_keys(tool: &str) -> Option<&'static [&'static str]> {
    match tool {
        "copy_file" => Some(&["fileId", "title"]),
        "update_file" => Some(&["fileId", "title", "description", "starred"]),
        "share_file" => Some(&["fileId", "emailAddress", "role"]),
        "trash_file" => Some(&["fileId"]),
        _ => None,
    }
}

/// Why a Drive lookup call cannot be described honestly on a card, `None` when
/// every argument it carries is shown and valid (ADR-0145).
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    let allowed = allowed_keys(&call.tool)?;
    let Some(arguments) = call.arguments.as_object() else {
        return Some(format!("{} arguments must be a JSON object", call.tool));
    };
    if let Some(extra) = arguments
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Some(format!(
            "`{extra}` cannot be shown on the confirmation card for `{}`",
            call.tool
        ));
    }
    if call.tool == "share_file" {
        return invalid_share(arguments);
    }
    None
}

fn invalid_share(arguments: &Map<String, Value>) -> Option<String> {
    let email = non_empty(arguments, "emailAddress");
    let role = non_empty(arguments, "role").and_then(|role| role_words(role, Lang::En));
    match (email, role) {
        (Some(_), Some(_)) => None,
        (None, _) => {
            Some("share_file needs `emailAddress` (public link sharing is not offered)".to_owned())
        }
        (Some(_), None) => {
            Some("share_file needs `role` set to `reader`, `commenter` or `writer`".to_owned())
        }
    }
}

/// Rewrites each Google Drive change call of `calls` and its spoken sentence
/// in `said` (same order), using `objects` for the file titles read from
/// Google. Other connections (Agenda, Gmail) are left unchanged.
pub(super) fn word(
    calls: &mut [PlannedCall],
    said: &mut [String],
    objects: &HashMap<ToolCallId, String>,
    lang: Lang,
) {
    let empty = Map::new();
    for (planned, said) in calls.iter_mut().zip(said) {
        if !planned
            .call
            .plugin_id
            .as_str()
            .starts_with(CONNECTION_OWNER_PREFIX)
        {
            continue;
        }
        let arguments = planned.call.arguments.as_object().unwrap_or(&empty);
        let file = objects.get(&planned.call.id).map(String::as_str);
        let Some((title, detail)) = wording(&planned.call.tool, file, arguments, lang) else {
            continue;
        };
        planned.value = detail;
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and optional detail block for a Drive change tool.
fn wording(
    tool: &str,
    file: Option<&str>,
    arguments: &Map<String, Value>,
    lang: Lang,
) -> Option<(String, Option<String>)> {
    match tool {
        "create_file" => create_file(arguments, lang),
        "copy_file" => Some(copy_file(file?, arguments, lang)),
        "update_file" => Some(update_file(file?, arguments, lang)),
        "share_file" => share_file(file?, arguments, lang),
        "trash_file" => Some((trash_file(file?, lang), None)),
        _ => None,
    }
}

fn create_file(arguments: &Map<String, Value>, lang: Lang) -> Option<(String, Option<String>)> {
    const ALLOWED: &[&str] = &["title", "textContent", "contentMimeType"];
    if !arguments.keys().all(|key| ALLOWED.contains(&key.as_str())) {
        return None;
    }
    let name = non_empty(arguments, "title")?;
    let title = match lang {
        Lang::Fr => format!("Créer le fichier « {name} »"),
        Lang::En => format!("Create the file “{name}”"),
    };
    let mime = non_empty(arguments, "contentMimeType");
    let text = arguments
        .get("textContent")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    let detail = match (mime, text, lang) {
        (Some(mime), Some(text), Lang::Fr) => Some(format!("Type : {mime}\n\n{text}")),
        (Some(mime), Some(text), Lang::En) => Some(format!("Type: {mime}\n\n{text}")),
        (None, Some(text), _) => Some(text.to_owned()),
        (Some(mime), None, Lang::Fr) => Some(format!("Type : {mime}")),
        (Some(mime), None, Lang::En) => Some(format!("Type: {mime}")),
        (None, None, _) => None,
    };
    Some((title, detail))
}

fn copy_file(file: &str, arguments: &Map<String, Value>, lang: Lang) -> (String, Option<String>) {
    let title = match (non_empty(arguments, "title"), lang) {
        (Some(new_title), Lang::Fr) => format!("Copier « {file} » en « {new_title} »"),
        (Some(new_title), Lang::En) => format!("Copy “{file}” as “{new_title}”"),
        (None, Lang::Fr) => format!("Copier « {file} »"),
        (None, Lang::En) => format!("Copy “{file}”"),
    };
    (title, None)
}

fn update_file(file: &str, arguments: &Map<String, Value>, lang: Lang) -> (String, Option<String>) {
    let new_title = non_empty(arguments, "title");
    let description = arguments.get("description").and_then(Value::as_str);
    let starred = arguments.get("starred").and_then(Value::as_bool);
    if let (Some(new_title), None, None) = (new_title, description, starred) {
        let sentence = match lang {
            Lang::Fr => format!("Renommer « {file} » en « {new_title} »"),
            Lang::En => format!("Rename “{file}” to “{new_title}”"),
        };
        return (sentence, None);
    }
    let sentence = match lang {
        Lang::Fr => format!("Modifier « {file} »"),
        Lang::En => format!("Update “{file}”"),
    };
    let mut lines = Vec::new();
    if let Some(new_title) = new_title {
        lines.push(match lang {
            Lang::Fr => format!("Nouveau nom : {new_title}"),
            Lang::En => format!("New name: {new_title}"),
        });
    }
    if let Some(description) = description {
        lines.push(match (description.is_empty(), lang) {
            (true, Lang::Fr) => "Description : (effacée)".to_owned(),
            (true, Lang::En) => "Description: (cleared)".to_owned(),
            (false, Lang::Fr) => format!("Description : {description}"),
            (false, Lang::En) => format!("Description: {description}"),
        });
    }
    if let Some(starred) = starred {
        lines.push(match (starred, lang) {
            (true, Lang::Fr) => "Favori : oui".to_owned(),
            (false, Lang::Fr) => "Favori : non".to_owned(),
            (true, Lang::En) => "Starred: yes".to_owned(),
            (false, Lang::En) => "Starred: no".to_owned(),
        });
    }
    let detail = (!lines.is_empty()).then(|| lines.join("\n"));
    (sentence, detail)
}

fn share_file(
    file: &str,
    arguments: &Map<String, Value>,
    lang: Lang,
) -> Option<(String, Option<String>)> {
    let email = non_empty(arguments, "emailAddress")?;
    let role = role_words(non_empty(arguments, "role")?, lang)?;
    let (title, detail) = match lang {
        Lang::Fr => (
            format!("Partager « {file} » avec {email} ({role})"),
            format!("Fichier : {file}\nAvec : {email}\nDroit : {role}"),
        ),
        Lang::En => (
            format!("Share “{file}” with {email} ({role})"),
            format!("File: {file}\nWith: {email}\nAccess: {role}"),
        ),
    };
    Some((title, Some(detail)))
}

fn trash_file(file: &str, lang: Lang) -> String {
    match lang {
        Lang::Fr => format!("Mettre « {file} » à la corbeille"),
        Lang::En => format!("Move “{file}” to the trash"),
    }
}

/// A Google Drive sharing role in plain words.
fn role_words(role: &str, lang: Lang) -> Option<&'static str> {
    match (role.to_ascii_lowercase().as_str(), lang) {
        ("reader" | "viewer", Lang::Fr) => Some("lire"),
        ("reader" | "viewer", Lang::En) => Some("view"),
        ("commenter", Lang::Fr) => Some("commenter"),
        ("commenter", Lang::En) => Some("comment"),
        ("writer" | "editor", Lang::Fr) => Some("modifier"),
        ("writer" | "editor", Lang::En) => Some("edit"),
        _ => None,
    }
}

fn non_empty<'a>(arguments: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason, PluginId, ToolCall};
    use serde_json::json;

    use super::*;

    fn worded(
        tool: &str,
        file: Option<&str>,
        arguments: Value,
        lang: Lang,
    ) -> (PlannedCall, String) {
        let mut calls = [PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new(format!("{CONNECTION_OWNER_PREFIX}drive-1")),
                tool: tool.to_owned(),
                arguments,
                decision: Some(Decision::Ask),
                summary: None,
                label: None,
            },
            summary: tool.to_owned(),
            read_only: false,
            reason: Some(PermissionReason::OnlineService),
            needs_validation: true,
            value: Some("raw".to_owned()),
            folder: None,
            always: AlwaysOffer::Tool,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        let objects = file.map_or_else(HashMap::new, |name| {
            HashMap::from([(ToolCallId::new("c1"), name.to_owned())])
        });
        word(&mut calls, &mut said, &objects, lang);
        let ([call], [said]) = (calls, said);
        (call, said)
    }

    #[test]
    fn create_file_shows_the_title_and_the_text() {
        let (call, said) = worded(
            "create_file",
            None,
            json!({
                "title": "Notes.txt",
                "textContent": "Bonjour",
                "contentMimeType": "text/plain",
            }),
            Lang::Fr,
        );
        assert_eq!(said, "Créer le fichier « Notes.txt »");
        assert_eq!(call.summary, said);
        assert_eq!(call.value.as_deref(), Some("Type : text/plain\n\nBonjour"));
    }

    #[test]
    fn copy_file_names_the_file_and_optional_new_title_without_file_id() {
        let (renamed, said) = worded(
            "copy_file",
            Some("Contrat.pdf"),
            json!({ "fileId": "secret-id-42", "title": "Contrat v2.pdf" }),
            Lang::Fr,
        );
        assert_eq!(said, "Copier « Contrat.pdf » en « Contrat v2.pdf »");
        assert_eq!(renamed.value, None);
        assert!(!said.contains("secret-id-42"));

        let (same, said) = worded(
            "copy_file",
            Some("Contrat.pdf"),
            json!({ "fileId": "secret-id-42" }),
            Lang::En,
        );
        assert_eq!(said, "Copy “Contrat.pdf”");
        assert_eq!(same.value, None);
    }

    #[test]
    fn update_file_names_the_file_new_name_and_description_without_file_id() {
        let (rename, said) = worded(
            "update_file",
            Some("Brouillon.txt"),
            json!({ "fileId": "id-7", "title": "Final.txt" }),
            Lang::Fr,
        );
        assert_eq!(said, "Renommer « Brouillon.txt » en « Final.txt »");
        assert_eq!(rename.value, None);

        let (full, said) = worded(
            "update_file",
            Some("Brouillon.txt"),
            json!({
                "fileId": "id-7",
                "title": "Final.txt",
                "description": "Version relue",
                "starred": true,
            }),
            Lang::Fr,
        );
        assert_eq!(said, "Modifier « Brouillon.txt »");
        assert_eq!(
            full.value.as_deref(),
            Some("Nouveau nom : Final.txt\nDescription : Version relue\nFavori : oui")
        );
        assert!(!full.value.as_deref().unwrap().contains("id-7"));
    }

    #[test]
    fn share_file_names_file_recipient_and_role_in_words_without_file_id() {
        for (role, fr, en) in [
            ("reader", "lire", "view"),
            ("commenter", "commenter", "comment"),
            ("writer", "modifier", "edit"),
        ] {
            let (call_fr, said_fr) = worded(
                "share_file",
                Some("Contrat.pdf"),
                json!({ "fileId": "id-9", "emailAddress": "alex@example.com", "role": role }),
                Lang::Fr,
            );
            assert_eq!(
                said_fr,
                format!("Partager « Contrat.pdf » avec alex@example.com ({fr})")
            );
            assert_eq!(
                call_fr.value.as_deref(),
                Some(
                    format!("Fichier : Contrat.pdf\nAvec : alex@example.com\nDroit : {fr}")
                        .as_str()
                )
            );
            assert!(!call_fr.value.as_deref().unwrap().contains("id-9"));

            let (_, said_en) = worded(
                "share_file",
                Some("Contrat.pdf"),
                json!({ "fileId": "id-9", "emailAddress": "alex@example.com", "role": role }),
                Lang::En,
            );
            assert_eq!(
                said_en,
                format!("Share “Contrat.pdf” with alex@example.com ({en})")
            );
        }
    }

    #[test]
    fn trash_file_names_the_file_without_file_id() {
        let (call, said) = worded(
            "trash_file",
            Some("Ancien.pdf"),
            json!({ "fileId": "id-55" }),
            Lang::Fr,
        );
        assert_eq!(said, "Mettre « Ancien.pdf » à la corbeille");
        assert_eq!(call.summary, said);
        assert_eq!(call.value, None);
        assert!(!said.contains("id-55"));
    }

    #[test]
    fn gmail_and_agenda_tools_are_left_unchanged() {
        let (call, said) = worded(
            "send_message",
            None,
            json!({ "to": ["alex@example.com"] }),
            Lang::Fr,
        );
        assert_eq!(said, "Utiliser un outil");
        assert_eq!(call.summary, "send_message");
        assert_eq!(call.value.as_deref(), Some("raw"));
    }

    #[test]
    fn third_party_create_file_and_unshown_drive_arguments_are_guarded() {
        let (other, said) = worded(
            "create_file",
            None,
            json!({ "path": "README.md", "content": "hi" }),
            Lang::Fr,
        );
        assert_eq!(said, "Utiliser un outil");
        assert_eq!(other.summary, "create_file");
        assert_eq!(other.value.as_deref(), Some("raw"));

        let make = |tool: &str, arguments: Value| ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(format!("{CONNECTION_OWNER_PREFIX}drive-1")),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        };
        assert!(
            invalid_call(&make(
                "share_file",
                json!({
                    "fileId": "f1",
                    "emailAddress": "alex@example.com",
                    "role": "reader",
                    "permissionId": "anyoneWithLink",
                }),
            ))
            .is_some()
        );
        assert!(
            invalid_call(&make(
                "update_file",
                json!({ "fileId": "f1", "title": "x", "parentId": "p1" }),
            ))
            .is_some()
        );
        assert!(
            invalid_call(&make(
                "share_file",
                json!({ "fileId": "f1", "emailAddress": "alex@example.com", "role": "reader" }),
            ))
            .is_none()
        );
    }
}

//! Cards for Google Drive changes (ADR-0145): one clear sentence per tool
//! (`create_file`, `copy_file`, `update_file`, `share_file`, `trash_file`),
//! naming the file from the title Google gave and never showing a raw
//! `fileId`. Lookup tools parse their arguments into typed structs with
//! unknown fields refused so nothing sent to Google is hidden from the card.

use std::collections::HashMap;

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};
use serde::de::{Error as _, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::sending_card;

/// Keys recognised on a Drive `create_file` call; any other key marks another
/// server's tool, which this card leaves untouched.
const CREATE_FILE_KEYS: [&str; 3] = ["title", "textContent", "contentMimeType"];

/// A Google Drive sharing role (ADR-0145).
#[derive(Clone, Copy)]
enum ShareRole {
    Reader,
    Commenter,
    Writer,
}

impl ShareRole {
    fn parse(raw: &str) -> Option<Self> {
        if raw.eq_ignore_ascii_case("reader") || raw.eq_ignore_ascii_case("viewer") {
            Some(Self::Reader)
        } else if raw.eq_ignore_ascii_case("commenter") {
            Some(Self::Commenter)
        } else if raw.eq_ignore_ascii_case("writer") || raw.eq_ignore_ascii_case("editor") {
            Some(Self::Writer)
        } else {
            None
        }
    }

    fn words(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Reader, Lang::Fr) => "lire",
            (Self::Reader, Lang::En) => "view",
            (Self::Commenter, Lang::Fr) => "commenter",
            (Self::Commenter, Lang::En) => "comment",
            (Self::Writer, Lang::Fr) => "modifier",
            (Self::Writer, Lang::En) => "edit",
        }
    }
}

/// Borrows a JSON string from `&Value`, saying `"a string"` on another type.
struct BorrowedStr;

impl<'de> Visitor<'de> for BorrowedStr {
    type Value = &'de str;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a string")
    }

    fn visit_borrowed_str<E>(self, value: &'de str) -> Result<Self::Value, E> {
        Ok(value)
    }
}

fn raw_str<'de, D>(deserializer: D, field: &str) -> Result<&'de str, D::Error>
where
    D: Deserializer<'de>,
{
    deserializer
        .deserialize_str(BorrowedStr)
        .map_err(|err| D::Error::custom(format!("`{field}`: {err}")))
}

fn non_empty_str<'de, D>(deserializer: D, field: &str) -> Result<&'de str, D::Error>
where
    D: Deserializer<'de>,
{
    let text = raw_str(deserializer, field)?.trim();
    if text.is_empty() {
        return Err(D::Error::custom(format!("`{field}` must not be empty")));
    }
    Ok(text)
}

fn file_id<'de, D>(deserializer: D) -> Result<(), D::Error>
where
    D: Deserializer<'de>,
{
    non_empty_str(deserializer, "fileId").map(|_| ())
}

fn non_empty_title<'de, D>(deserializer: D) -> Result<&'de str, D::Error>
where
    D: Deserializer<'de>,
{
    non_empty_str(deserializer, "title")
}

fn some_title<'de, D>(deserializer: D) -> Result<Option<&'de str>, D::Error>
where
    D: Deserializer<'de>,
{
    non_empty_str(deserializer, "title").map(Some)
}

fn some_description<'de, D>(deserializer: D) -> Result<Option<&'de str>, D::Error>
where
    D: Deserializer<'de>,
{
    raw_str(deserializer, "description").map(Some)
}

fn some_starred<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    bool::deserialize(deserializer)
        .map(Some)
        .map_err(|err| D::Error::custom(format!("`starred`: {err}")))
}

fn some_text_content<'de, D>(deserializer: D) -> Result<Option<&'de str>, D::Error>
where
    D: Deserializer<'de>,
{
    raw_str(deserializer, "textContent").map(Some)
}

fn some_mime_type<'de, D>(deserializer: D) -> Result<Option<&'de str>, D::Error>
where
    D: Deserializer<'de>,
{
    raw_str(deserializer, "contentMimeType").map(Some)
}

fn email_address<'de, D>(deserializer: D) -> Result<&'de str, D::Error>
where
    D: Deserializer<'de>,
{
    non_empty_str(deserializer, "emailAddress")
        .map_err(|err| D::Error::custom(format!("{err} (public link sharing is not offered)")))
}

fn share_role<'de, D>(deserializer: D) -> Result<ShareRole, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = raw_str(deserializer, "role")?.trim();
    ShareRole::parse(raw)
        .ok_or_else(|| D::Error::custom("`role` must be `reader`, `commenter` or `writer`"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateFile<'a> {
    #[serde(borrow, deserialize_with = "non_empty_title")]
    title: &'a str,
    #[serde(
        rename = "textContent",
        default,
        borrow,
        deserialize_with = "some_text_content"
    )]
    text_content: Option<&'a str>,
    #[serde(
        rename = "contentMimeType",
        default,
        borrow,
        deserialize_with = "some_mime_type"
    )]
    content_mime_type: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyFile<'a> {
    #[serde(rename = "fileId", deserialize_with = "file_id")]
    _file_id: (),
    #[serde(default, borrow, deserialize_with = "some_title")]
    title: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateFile<'a> {
    #[serde(rename = "fileId", deserialize_with = "file_id")]
    _file_id: (),
    #[serde(default, borrow, deserialize_with = "some_title")]
    title: Option<&'a str>,
    #[serde(default, borrow, deserialize_with = "some_description")]
    description: Option<&'a str>,
    #[serde(default, deserialize_with = "some_starred")]
    starred: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShareFile<'a> {
    #[serde(rename = "fileId", deserialize_with = "file_id")]
    _file_id: (),
    #[serde(rename = "emailAddress", borrow, deserialize_with = "email_address")]
    email_address: &'a str,
    #[serde(deserialize_with = "share_role")]
    role: ShareRole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrashFile {
    #[serde(rename = "fileId", deserialize_with = "file_id")]
    _file_id: (),
}

/// A Drive lookup change whose arguments are all known and valid (ADR-0145).
enum LookupChange<'a> {
    Copy {
        title: Option<&'a str>,
    },
    Update {
        title: Option<&'a str>,
        description: Option<&'a str>,
        starred: Option<bool>,
    },
    Share {
        email: &'a str,
        role: ShareRole,
    },
    Trash,
}

/// Parses a Drive lookup call (`copy_file`, `update_file`, `share_file`,
/// `trash_file`), or returns why it cannot be shown honestly; `None` for any
/// other tool (`create_file` included).
fn parse_lookup(call: &ToolCall) -> Option<Result<LookupChange<'_>, String>> {
    let arguments = &call.arguments;
    let parsed = match call.tool.as_str() {
        "copy_file" => parse_object(arguments, |args| {
            let read = CopyFile::deserialize(args).map_err(|err| err.to_string())?;
            Ok(LookupChange::Copy { title: read.title })
        }),
        "update_file" => parse_object(arguments, |args| {
            let read = UpdateFile::deserialize(args).map_err(|err| err.to_string())?;
            if read.title.is_none() && read.description.is_none() && read.starred.is_none() {
                return Err("needs at least one of `title`, `description` or `starred`".to_owned());
            }
            Ok(LookupChange::Update {
                title: read.title,
                description: read.description,
                starred: read.starred,
            })
        }),
        "share_file" => parse_object(arguments, |args| {
            let read = ShareFile::deserialize(args).map_err(|err| err.to_string())?;
            Ok(LookupChange::Share {
                email: read.email_address,
                role: read.role,
            })
        }),
        "trash_file" => parse_object(arguments, |args| {
            TrashFile::deserialize(args)
                .map(|_| LookupChange::Trash)
                .map_err(|err| err.to_string())
        }),
        _ => return None,
    };
    Some(parsed.map_err(|reason| format!("nothing was done by `{}`: {reason}", call.tool)))
}

fn parse_object<'a, T>(
    arguments: &'a Value,
    parse: impl FnOnce(&'a Value) -> Result<T, String>,
) -> Result<T, String> {
    if !arguments.is_object() {
        return Err("arguments must be a JSON object".to_owned());
    }
    parse(arguments)
}

/// Why a Drive lookup call cannot be described honestly on a card, `None` when
/// every argument it carries is shown and valid (ADR-0145).
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    parse_lookup(call)?.err()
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
    for (planned, said) in calls.iter_mut().zip(said) {
        if !planned
            .call
            .plugin_id
            .as_str()
            .starts_with(CONNECTION_OWNER_PREFIX)
        {
            continue;
        }
        let file = objects.get(&planned.call.id).map(String::as_str);
        let Some((title, detail)) = wording(&planned.call, file, lang) else {
            continue;
        };
        planned.value = detail;
        // The title moves into `planned.summary` after copying into the call
        // and the spoken sentence, which each keep their own copy.
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and optional detail block for a Drive change tool.
fn wording(call: &ToolCall, file: Option<&str>, lang: Lang) -> Option<(String, Option<String>)> {
    if call.tool == "create_file" {
        return create_file(&call.arguments, lang);
    }
    let file = file?;
    let change = parse_lookup(call)?.ok()?;
    Some(lookup_wording(&change, file, lang))
}

fn create_file(arguments: &Value, lang: Lang) -> Option<(String, Option<String>)> {
    let map = arguments.as_object()?;
    if map.is_empty()
        || !map
            .keys()
            .all(|key| CREATE_FILE_KEYS.contains(&key.as_str()))
    {
        return None;
    }
    let Ok(read) = CreateFile::deserialize(arguments) else {
        let title = match lang {
            Lang::Fr => "Créer un fichier".to_owned(),
            Lang::En => "Create a file".to_owned(),
        };
        return Some((title, Some(sending_card::whole(map, lang))));
    };
    let title = match lang {
        Lang::Fr => format!("Créer le fichier « {} »", read.title),
        Lang::En => format!("Create the file “{}”", read.title),
    };
    let mime = read
        .content_mime_type
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let text = read.text_content.filter(|value| !value.is_empty());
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

fn lookup_wording(change: &LookupChange<'_>, file: &str, lang: Lang) -> (String, Option<String>) {
    match *change {
        LookupChange::Copy { title } => copy_file(file, title, lang),
        LookupChange::Update {
            title,
            description,
            starred,
        } => update_file(file, title, description, starred, lang),
        LookupChange::Share { email, role } => share_file(file, email, role, lang),
        LookupChange::Trash => (trash_file(file, lang), None),
    }
}

fn copy_file(file: &str, new_title: Option<&str>, lang: Lang) -> (String, Option<String>) {
    let title = match (new_title, lang) {
        (Some(new_title), Lang::Fr) => format!("Copier « {file} » en « {new_title} »"),
        (Some(new_title), Lang::En) => format!("Copy “{file}” as “{new_title}”"),
        (None, Lang::Fr) => format!("Copier « {file} »"),
        (None, Lang::En) => format!("Copy “{file}”"),
    };
    (title, None)
}

fn update_file(
    file: &str,
    new_title: Option<&str>,
    description: Option<&str>,
    starred: Option<bool>,
    lang: Lang,
) -> (String, Option<String>) {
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
    (sentence, Some(lines.join("\n")))
}

fn share_file(file: &str, email: &str, role: ShareRole, lang: Lang) -> (String, Option<String>) {
    let role = role.words(lang);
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
    (title, Some(detail))
}

fn trash_file(file: &str, lang: Lang) -> String {
    match lang {
        Lang::Fr => format!("Mettre « {file} » à la corbeille"),
        Lang::En => format!("Move “{file}” to the trash"),
    }
}

#[cfg(test)]
mod tests;

//! Cards for Google Docs changes (ADR-0148): one sentence per translated
//! action (`append_to_doc`, `replace_in_doc`), naming the document from the
//! title Google gave and showing every character written. Replacing says that
//! every occurrence changes. A call the card cannot show whole is refused.

use std::collections::HashMap;

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use jarvis_protocol::connection::{docs, reorders_text};
use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};
use serde::Deserialize;

/// The tool that reads a document's title, which tells these calls apart from
/// another server's tools of the same names.
pub(super) const LOOKUP_TOOL: &str = docs::READ_DOC;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendArguments {
    #[serde(rename = "documentId")]
    document_id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceArguments {
    #[serde(rename = "documentId")]
    document_id: String,
    find: String,
    replace: String,
}

/// A change the card can show whole.
enum Change {
    Append { text: String },
    Replace { find: String, replace: String },
}

/// `call` as a Docs change, or why it cannot run; `None` for another tool.
fn parse(call: &ToolCall) -> Option<Result<Change, String>> {
    let arguments = &call.arguments;
    let change = match call.tool.as_str() {
        docs::APPEND_TO_DOC => AppendArguments::deserialize(arguments)
            .map_err(|err| err.to_string())
            .and_then(|read| {
                if read.document_id.trim().is_empty() {
                    return Err("`documentId` cannot be empty".to_owned());
                }
                if read.text.is_empty() {
                    return Err("`text` cannot be empty".to_owned());
                }
                check_shown(&read.text)?;
                Ok(Change::Append { text: read.text })
            }),
        docs::REPLACE_IN_DOC => ReplaceArguments::deserialize(arguments)
            .map_err(|err| err.to_string())
            .and_then(|read| {
                if read.document_id.trim().is_empty() {
                    return Err("`documentId` cannot be empty".to_owned());
                }
                if read.find.is_empty() {
                    return Err("`find` cannot be empty".to_owned());
                }
                check_shown(&read.find)?;
                check_shown(&read.replace)?;
                Ok(Change::Replace {
                    find: read.find,
                    replace: read.replace,
                })
            }),
        _ => return None,
    };
    Some(change.map_err(|reason| format!("nothing was done by `{}`: {reason}", call.tool)))
}

/// Why a Docs change cannot run, `None` when its card can show all of it.
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    parse(call)?.err()
}

/// Refuses characters the card cannot show honestly: control characters other
/// than newlines and tabs, line/paragraph separators, bidi reordering marks
/// and invisible characters. Emoji joiners and variation selectors pass.
fn check_shown(text: &str) -> Result<(), String> {
    let unshown = |ch: char| {
        let disallowed_control = ch.is_control() && !matches!(ch, '\n' | '\t');
        disallowed_control
            || matches!(ch, '\u{2028}' | '\u{2029}')
            || reorders_text(ch)
            || (is_invisible(ch)
                && !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}'))
    };
    if text.chars().any(unshown) {
        return Err(
            "a text holds invisible, control or reordering characters, which the card cannot show"
                .to_owned(),
        );
    }
    Ok(())
}

/// Unicode's `Default_Ignorable_Code_Point`: drawn as nothing.
fn is_invisible(ch: char) -> bool {
    CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(ch)
}

/// Rewrites each Docs change of `calls` whose document Google named in
/// `objects`, and its spoken sentence in `said` (same order).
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
        let Some(name) = objects.get(&planned.call.id) else {
            continue;
        };
        let Some(Ok(change)) = parse(&planned.call) else {
            continue;
        };
        let (title, detail) = wording(change, name, lang);
        planned.value = Some(detail);
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and the whole change it applies.
fn wording(change: Change, name: &str, lang: Lang) -> (String, String) {
    match change {
        Change::Append { text } => {
            let title = match lang {
                Lang::Fr => format!("Ajouter du texte à la fin de « {name} »"),
                Lang::En => format!("Add text to the end of “{name}”"),
            };
            (title, text)
        }
        Change::Replace { find, replace } => {
            let title = match lang {
                Lang::Fr => format!("Remplacer toutes les occurrences dans « {name} »"),
                Lang::En => format!("Replace every occurrence in “{name}”"),
            };
            let detail = match (replace.is_empty(), lang) {
                (true, Lang::Fr) => format!("Remplacer : {find}\nPar : (vide)"),
                (false, Lang::Fr) => format!("Remplacer : {find}\nPar : {replace}"),
                (true, Lang::En) => format!("Replace: {find}\nWith: (empty)"),
                (false, Lang::En) => format!("Replace: {find}\nWith: {replace}"),
            };
            (title, detail)
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason};
    use serde_json::{Value, json};

    use super::*;
    use crate::permissions::test_support;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        let owner = format!("{CONNECTION_OWNER_PREFIX}docs-1");
        ToolCall {
            arguments,
            decision: Some(Decision::Ask),
            ..test_support::call(&owner, tool)
        }
    }

    fn worded(tool: &str, arguments: Value, lang: Lang) -> (String, Option<String>) {
        let mut calls = [PlannedCall {
            call: call(tool, arguments),
            summary: tool.to_owned(),
            read_only: false,
            reason: Some(PermissionReason::OnlineService),
            needs_validation: true,
            value: Some("raw".to_owned()),
            folder: None,
            always: AlwaysOffer::Tool,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        let objects = HashMap::from([(ToolCallId::new("c1"), "Compte rendu".to_owned())]);
        word(&mut calls, &mut said, &objects, lang);
        let ([planned], [said]) = (calls, said);
        assert_eq!(planned.summary, said);
        assert!(!said.contains("raw-id"));
        (said, planned.value)
    }

    #[test]
    fn append_names_the_document_and_shows_the_whole_text() {
        let (said, value) = worded(
            docs::APPEND_TO_DOC,
            json!({ "documentId": "raw-id", "text": "Point 1\nPoint 2" }),
            Lang::Fr,
        );
        assert_eq!(said, "Ajouter du texte à la fin de « Compte rendu »");
        assert_eq!(value.as_deref(), Some("Point 1\nPoint 2"));

        let (said, value) = worded(
            docs::APPEND_TO_DOC,
            json!({ "documentId": "raw-id", "text": "Summary" }),
            Lang::En,
        );
        assert_eq!(said, "Add text to the end of “Compte rendu”");
        assert_eq!(value.as_deref(), Some("Summary"));
    }

    #[test]
    fn replace_says_every_occurrence_changes_and_shows_both_texts() {
        let (said, value) = worded(
            docs::REPLACE_IN_DOC,
            json!({ "documentId": "raw-id", "find": "Brouillon", "replace": "Final" }),
            Lang::Fr,
        );
        assert_eq!(
            said,
            "Remplacer toutes les occurrences dans « Compte rendu »"
        );
        assert_eq!(value.as_deref(), Some("Remplacer : Brouillon\nPar : Final"));

        let (said, value) = worded(
            docs::REPLACE_IN_DOC,
            json!({ "documentId": "raw-id", "find": "TODO", "replace": "" }),
            Lang::En,
        );
        assert_eq!(said, "Replace every occurrence in “Compte rendu”");
        assert_eq!(value.as_deref(), Some("Replace: TODO\nWith: (empty)"));
    }

    #[test]
    fn invalid_or_unshown_arguments_are_refused() {
        for (tool, arguments) in [
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": "" }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": "ok", "extra": true }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": "a\u{202e}b" }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": "a\u{200b}b" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "", "replace": "x" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "a", "replace": "b\u{0000}" }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "   ", "text": "ok" }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": 42, "text": "ok" }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": 42 }),
            ),
            (
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": null }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": null, "find": "a", "replace": "b" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": ["a"], "replace": "b" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "a", "replace": true }),
            ),
        ] {
            assert!(
                invalid_call(&call(tool, arguments.clone())).is_some(),
                "{tool}: {arguments}"
            );
        }
        // Emoji with joiner and variation selector, plus newlines and tabs, pass.
        assert_eq!(
            invalid_call(&call(
                docs::APPEND_TO_DOC,
                json!({ "documentId": "d1", "text": "Salut 👩‍💻\n\tsuite ❤️" }),
            )),
            None
        );
    }
}

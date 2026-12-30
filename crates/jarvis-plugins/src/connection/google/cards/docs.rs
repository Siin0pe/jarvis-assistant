//! Cards for Google Docs changes (ADR-0148): one sentence per translated
//! action (`append_to_doc`, `replace_in_doc`), naming the document from the
//! title Google gave and showing every character written. Replacing says that
//! every occurrence changes. A call the card cannot show whole is refused.

use jarvis_protocol::connection::docs::{self, AppendArguments, ReplaceArguments};
use jarvis_protocol::{CallCard, CallRefusal, CardDetail, Lang, ToolCall};

use super::change::{check_shown, replacement};
use super::messages;

/// A change the card can show whole.
enum Change {
    Append { text: String },
    Replace { find: String, replace: String },
}

/// `call` as a Docs change, or why it cannot run; `None` for another tool.
fn parse(call: &ToolCall) -> Option<Result<Change, String>> {
    let arguments = &call.arguments;
    let change = match call.tool.as_str() {
        docs::APPEND_TO_DOC => AppendArguments::parse(arguments).and_then(|read| {
            check_shown(&read.text)?;
            Ok(Change::Append { text: read.text })
        }),
        docs::REPLACE_IN_DOC => ReplaceArguments::parse(arguments).and_then(|read| {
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
fn invalid_call(call: &ToolCall) -> Option<String> {
    parse(call)?.err()
}

/// Why a change is refused, card or not.
pub(super) fn refusal(call: &ToolCall) -> Option<CallRefusal> {
    invalid_call(call).map(CallRefusal::Always)
}

/// The card of a Docs change, `name` the title read from Google; `None` for
/// another tool, or without the title.
pub(super) fn card(call: &ToolCall, name: Option<&str>, lang: Lang) -> Option<CallCard> {
    let name = name?;
    let change = parse(call)?.ok()?;
    let (title, detail) = wording(change, name, lang);
    let detail = CardDetail::Text(detail);
    Some(CallCard { title, detail })
}

/// The card's sentence and the whole change it applies.
fn wording(change: Change, name: &str, lang: Lang) -> (String, String) {
    match change {
        Change::Append { text } => {
            // `insertText` with no tab writes in the first one (Google Docs API).
            let title = messages::doc_append(lang, name);
            (title, text)
        }
        Change::Replace { find, replace } => {
            let title = messages::doc_replace(lang, name);
            let detail = replacement(&find, &replace, lang);
            (title, detail)
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Decision, PluginId, ToolCallId};
    use serde_json::{Value, json};

    use super::*;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(format!("{CONNECTION_OWNER_PREFIX}docs-1")),
            tool: tool.to_owned(),
            arguments,
            decision: Some(Decision::Ask),
            summary: None,
            label: None,
        }
    }

    fn worded(tool: &str, arguments: Value, lang: Lang) -> (String, Option<String>) {
        let shown = card(&call(tool, arguments), Some("Compte rendu"), lang).expect("a card");
        assert!(!shown.title.contains("raw-id"));
        let value = match shown.detail {
            CardDetail::Empty => None,
            CardDetail::Text(text) => Some(text),
            CardDetail::EveryArgument => panic!("this card words its own detail"),
        };
        (shown.title, value)
    }

    #[test]
    fn append_names_the_document_and_shows_the_whole_text() {
        let (said, value) = worded(
            docs::APPEND_TO_DOC,
            json!({ "documentId": "raw-id", "text": "Point 1\nPoint 2" }),
            Lang::Fr,
        );
        assert_eq!(
            said,
            "Ajouter du texte à la fin de « Compte rendu » (premier onglet)"
        );
        assert_eq!(value.as_deref(), Some("Point 1\nPoint 2"));

        let (said, value) = worded(
            docs::APPEND_TO_DOC,
            json!({ "documentId": "raw-id", "text": "Summary" }),
            Lang::En,
        );
        assert_eq!(said, "Add text to the end of “Compte rendu” (first tab)");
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
                json!({ "documentId": "d1", "text": " \n\t" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": " ", "replace": "" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "a", "replace": "\u{200d}" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "a\nPar : b", "replace": "" }),
            ),
            (
                docs::REPLACE_IN_DOC,
                json!({ "documentId": "d1", "find": "a", "replace": "\n" }),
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

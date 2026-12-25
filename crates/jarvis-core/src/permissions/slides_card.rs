//! Cards for Google Slides changes (ADR-0148): one sentence per translated
//! action (`replace_in_slides`, `add_slide`), naming the presentation from
//! the title Google gave and showing every character written. Replacing says
//! that every occurrence changes, matching case. A call the card cannot show
//! whole is refused.

use std::collections::HashMap;

use jarvis_protocol::connection::slides::{self, AddSlideArguments, ReplaceArguments};
use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};

use super::shown_text::{check_shown, is_invisible, replacement};

/// The tool that reads a presentation's title, which tells these calls apart
/// from another server's tools of the same names.
pub(super) const LOOKUP_TOOL: &str = slides::READ_PRESENTATION;

/// A change the card can show whole.
enum Change {
    Replace { find: String, replace: String },
    Add { title: String, text: String },
}

/// `call` as a Slides change, or why it cannot run; `None` for another tool.
fn parse(call: &ToolCall) -> Option<Result<Change, String>> {
    let arguments = &call.arguments;
    let change = match call.tool.as_str() {
        slides::REPLACE_IN_SLIDES => ReplaceArguments::parse(arguments).and_then(|read| {
            check_read(&read.find)?;
            if !read.replace.is_empty() {
                check_read(&read.replace)?;
            }
            Ok(Change::Replace {
                find: read.find,
                replace: read.replace,
            })
        }),
        slides::ADD_SLIDE => AddSlideArguments::parse(arguments).and_then(|read| {
            check_read(&read.title)?;
            check_read(&read.text)?;
            Ok(Change::Add {
                title: read.title,
                text: read.text,
            })
        }),
        _ => return None,
    };
    Some(change.map_err(|reason| format!("nothing was done by `{}`: {reason}", call.tool)))
}

/// A text the card shows whole, and that shows as something: emoji joiners
/// alone would read as nothing.
fn check_read(text: &str) -> Result<(), String> {
    check_shown(text)?;
    if text.chars().all(|ch| ch.is_whitespace() || is_invisible(ch)) {
        return Err("a text holds only hidden characters".to_owned());
    }
    Ok(())
}

/// Why a Slides change cannot run, `None` when its card can show all of it.
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    parse(call)?.err()
}

/// Rewrites each Slides change of `calls` whose presentation Google named in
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
        let (title, detail) = wording(&change, name, lang);
        planned.value = Some(detail);
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and the whole change it applies.
fn wording(change: &Change, name: &str, lang: Lang) -> (String, String) {
    match change {
        Change::Replace { find, replace } => {
            let sentence = match lang {
                Lang::Fr => format!(
                    "Remplacer toutes les occurrences dans « {name} », en respectant la casse"
                ),
                Lang::En => format!("Replace every occurrence in “{name}”, matching case"),
            };
            (sentence, replacement(find, replace, lang))
        }
        Change::Add { title, text } => {
            // `createSlide` with no index adds after the last (Google Slides API).
            match lang {
                Lang::Fr => (
                    format!("Ajouter une diapo à la fin de « {name} »"),
                    format!("Titre : {title}\nTexte : {text}"),
                ),
                Lang::En => (
                    format!("Add a slide at the end of “{name}”"),
                    format!("Title: {title}\nText: {text}"),
                ),
            }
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
        let owner = format!("{CONNECTION_OWNER_PREFIX}slides-1");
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
        let objects = HashMap::from([(ToolCallId::new("c1"), "Bilan".to_owned())]);
        word(&mut calls, &mut said, &objects, lang);
        let ([planned], [said]) = (calls, said);
        assert_eq!(planned.summary, said);
        (said, planned.value)
    }

    #[test]
    fn replace_says_every_occurrence_changes_and_case_counts() {
        let arguments = json!({ "presentationId": "raw-id", "find": "2025", "replace": "2026" });
        let (said, value) = worded(slides::REPLACE_IN_SLIDES, arguments.clone(), Lang::Fr);
        assert_eq!(
            said,
            "Remplacer toutes les occurrences dans « Bilan », en respectant la casse"
        );
        assert_eq!(value.as_deref(), Some("Remplacer : 2025\nPar : 2026"));

        let (said, value) = worded(slides::REPLACE_IN_SLIDES, arguments, Lang::En);
        assert_eq!(said, "Replace every occurrence in “Bilan”, matching case");
        assert_eq!(value.as_deref(), Some("Replace: 2025\nWith: 2026"));
    }

    #[test]
    fn adding_a_slide_shows_its_title_and_whole_text() {
        let arguments =
            json!({ "presentationId": "raw-id", "title": "Suite", "text": "Un\nDeux" });
        let (said, value) = worded(slides::ADD_SLIDE, arguments.clone(), Lang::Fr);
        assert_eq!(said, "Ajouter une diapo à la fin de « Bilan »");
        assert_eq!(value.as_deref(), Some("Titre : Suite\nTexte : Un\nDeux"));

        let (said, value) = worded(slides::ADD_SLIDE, arguments, Lang::En);
        assert_eq!(said, "Add a slide at the end of “Bilan”");
        assert_eq!(value.as_deref(), Some("Title: Suite\nText: Un\nDeux"));
    }

    #[test]
    fn a_text_the_card_cannot_show_is_refused() {
        for text in ["", "  ", "\u{200d}\u{fe0f}", "a\u{200b}b", "a\u{202e}b"] {
            for (tool, arguments) in [
                (
                    slides::ADD_SLIDE,
                    json!({ "presentationId": "p", "title": text, "text": "ok" }),
                ),
                (
                    slides::ADD_SLIDE,
                    json!({ "presentationId": "p", "title": "ok", "text": text }),
                ),
                (
                    slides::REPLACE_IN_SLIDES,
                    json!({ "presentationId": "p", "find": text, "replace": "ok" }),
                ),
            ] {
                assert!(
                    invalid_call(&call(tool, arguments.clone())).is_some(),
                    "{tool}: {arguments}"
                );
            }
        }
        assert_eq!(
            invalid_call(&call(
                slides::ADD_SLIDE,
                json!({ "presentationId": "p", "title": "Salut 👩‍💻", "text": "a\n\tb ❤️" }),
            )),
            None
        );
    }
}

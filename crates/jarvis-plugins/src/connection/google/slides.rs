//! Google Slides' tools and translated actions (ADR-0148): the two reads are
//! offered, and `update_presentation` is hidden behind `replace_in_slides`
//! and `add_slide`, translated right before sending.

use jarvis_protocol::connection::slides::{self, AddSlideArguments, ReplaceArguments};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::object_lookup::ObjectLookup;
use crate::offered::{Kept, Offered, Reworded, Translated};

const PRESENTATION_ID: (&str, &str) = (
    "presentationId",
    "The Google Slides presentation id, from the link the user pasted \
     (docs.google.com/presentation/d/ID/edit) or from search_files when Google Drive is linked.",
);

/// Google Slides' tools as the model gets them (ADR-0148): the two reads of
/// Google's list but the thumbnail, which answers an image's address, and two
/// narrow translated actions backed by `update_presentation`.
pub(super) const OFFERED: Offered = Offered {
    kept: Kept::Reworded,
    reworded: &[
        Reworded {
            tool: slides::READ_PRESENTATION,
            description: "Reads the title and slides of a Google Slides presentation by its \
                `presentationId`, which is in the link the user pasted \
                (docs.google.com/presentation/d/ID/edit) or comes from search_files when Google \
                Drive is linked; otherwise ask the user for the link, or to link Google Drive to \
                find the presentation by name. For a long presentation, or when the result is \
                cut: ask `fields` [\"title\", \"slides.objectId\"] for the list of slides, read \
                them one by one with read_slide_page, and tell the user which slides you did not \
                read.",
            without: &["commentsIncluded"],
            described: &[(
                "fields",
                "Leave it out to read everything; [\"title\", \"slides.objectId\"] lists the \
                 slides' ids only.",
            )],
        },
        Reworded {
            tool: slides::READ_SLIDE_PAGE,
            description: "Reads one slide of a Google Slides presentation. `pageId` is the \
                `objectId` of the slide, as read_presentation gives it: slide 3 is the third of \
                its list. `presentationId` is in the link the user pasted or comes from \
                search_files; otherwise ask the user for the link.",
            without: &["commentsIncluded", "fields"],
            described: &[],
        },
    ],
    translated: &[
        Translated {
            name: slides::REPLACE_IN_SLIDES,
            description: "Replaces every occurrence of `find` (exact text, case-sensitive, no \
                regular expression) with `replace` in all of a Google Slides presentation. The \
                user reads the presentation's name and both texts on a card before anything \
                changes. `presentationId` is in the link the user pasted \
                (docs.google.com/presentation/d/ID/edit) or comes from search_files when Google \
                Drive is linked; otherwise ask the user for the link, or to link Google Drive to \
                find the presentation by name.",
            target: slides::UPDATE_PRESENTATION,
            parameters: &[
                PRESENTATION_ID,
                (
                    "find",
                    "Exact text to replace, one line, case-sensitive. Every occurrence in the \
                     presentation changes.",
                ),
                ("replace", "Text that replaces every occurrence of `find`."),
            ],
            translate: translate_replace,
        },
        Translated {
            name: slides::ADD_SLIDE,
            description: "Adds one slide with a `title` and a `text` at the end of a Google \
                Slides presentation. The user reads the presentation's name, the title and the \
                text on a card before anything is written. `presentationId` is in the link the \
                user pasted (docs.google.com/presentation/d/ID/edit) or comes from search_files \
                when Google Drive is linked; otherwise ask the user for the link, or to link \
                Google Drive to find the presentation by name.",
            target: slides::UPDATE_PRESENTATION,
            parameters: &[
                PRESENTATION_ID,
                ("title", "The slide's title, one line of plain text."),
                (
                    "text",
                    "The slide's body, plain text: one line per point, no Markdown.",
                ),
            ],
            translate: translate_add_slide,
        },
    ],
};

/// Reads a presentation's title from Google before showing the card for a
/// Slides change (ADR-0148). The field and where it is read follow the REST
/// API; Google documents no field inside `content`, and no account tried it.
pub(super) const OBJECT: ObjectLookup = ObjectLookup {
    tools: slides::CHANGES,
    lookup_tool: slides::READ_PRESENTATION,
    id_arg: "presentationId",
    fields: &["title"],
    name_pointer: "/content/title",
};

/// Translates `replace_in_slides` into one `replaceAllText` request with
/// `matchCase: true` and literal matching (no regular expression).
fn translate_replace(arguments: &Value) -> Result<Map<String, Value>, String> {
    let read = ReplaceArguments::parse(arguments).map_err(|reason| refused(&reason))?;
    Ok(update_request(
        read.presentation_id,
        vec![json!({
            "replaceAllText": {
                "containsText": {
                    "text": read.find,
                    "matchCase": true,
                },
                "replaceText": read.replace,
            },
        })],
    ))
}

/// Translates `add_slide` into one call: `createSlide` naming the ids of its
/// title and body, then `insertText` into each, so Google applies all or none.
fn translate_add_slide(arguments: &Value) -> Result<Map<String, Value>, String> {
    let read = AddSlideArguments::parse(arguments).map_err(|reason| refused(&reason))?;
    // Unique in the presentation, 5 to 50 characters (Google Slides API).
    let title_id = format!("title_{}", Uuid::now_v7().simple());
    let body_id = format!("body_{}", Uuid::now_v7().simple());
    Ok(update_request(
        read.presentation_id,
        vec![
            json!({
                "createSlide": {
                    "slideLayoutReference": { "predefinedLayout": "TITLE_AND_BODY" },
                    "placeholderIdMappings": [
                        {
                            "layoutPlaceholder": { "type": "TITLE", "index": 0 },
                            "objectId": title_id,
                        },
                        {
                            "layoutPlaceholder": { "type": "BODY", "index": 0 },
                            "objectId": body_id,
                        },
                    ],
                },
            }),
            json!({ "insertText": { "objectId": title_id, "text": read.title } }),
            json!({ "insertText": { "objectId": body_id, "text": read.text } }),
        ],
    ))
}

fn refused(reason: &str) -> String {
    format!("Nothing was done: {reason}.")
}

fn update_request(presentation_id: String, requests: Vec<Value>) -> Map<String, Value> {
    let mut out = Map::with_capacity(2);
    out.insert("presentationId".to_owned(), Value::String(presentation_id));
    out.insert("requests".to_owned(), Value::Array(requests));
    out
}

#[cfg(test)]
mod tests;

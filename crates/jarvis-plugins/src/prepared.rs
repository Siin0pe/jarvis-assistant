//! What a plugin answers to the hidden `jarvis.prepare` tool, parsed strictly:
//! its card, refusal and lookup, the name of an object or its home line. A
//! value that breaks the shape, or holds a field it does not know, is refused.

use jarvis_protocol::{
    CallCard, CallRefusal, CardDetail, HomeLine, ObjectKind, ObjectTool, Prepared,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparedAnswer {
    refusal: Option<RefusalAnswer>,
    card: Option<CardAnswer>,
    lookup: Option<LookupAnswer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusalAnswer {
    when: RefusalWhen,
    reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RefusalWhen {
    Always,
    BeforeCard,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CardAnswer {
    title: String,
    detail: DetailAnswer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DetailAnswer {
    kind: DetailKind,
    text: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DetailKind {
    Empty,
    EveryArgument,
    Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookupAnswer {
    tool: String,
    kind: LookupKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum LookupKind {
    File,
    Spreadsheet,
    Document,
    Presentation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectAnswer {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeAnswer {
    line: Option<HomeLine>,
}

/// The card, refusal and lookup a plugin prepared in its card phase.
pub(crate) fn card(value: Value) -> Option<Prepared> {
    let answer: PreparedAnswer = serde_json::from_value(value).ok()?;
    let refusal = match answer.refusal {
        None => None,
        Some(refusal) => {
            if refusal.reason.trim().is_empty() {
                return None;
            }
            Some(match refusal.when {
                RefusalWhen::Always => CallRefusal::Always(refusal.reason),
                RefusalWhen::BeforeCard => CallRefusal::BeforeCard(refusal.reason),
            })
        }
    };
    let lookup = match answer.lookup {
        None => None,
        Some(lookup) => {
            if lookup.tool.trim().is_empty() {
                return None;
            }
            let kind = match lookup.kind {
                LookupKind::File => ObjectKind::File,
                LookupKind::Spreadsheet => ObjectKind::Spreadsheet,
                LookupKind::Document => ObjectKind::Document,
                LookupKind::Presentation => ObjectKind::Presentation,
            };
            Some(ObjectTool {
                name: lookup.tool,
                kind,
            })
        }
    };
    let card = match answer.card {
        None => None,
        Some(card) => {
            if card.title.trim().is_empty() {
                return None;
            }
            let detail = match (card.detail.kind, card.detail.text) {
                (DetailKind::Empty, None) => CardDetail::Empty,
                (DetailKind::EveryArgument, None) => CardDetail::EveryArgument,
                (DetailKind::Text, Some(text)) => CardDetail::Text(text),
                _ => return None,
            };
            Some(CallCard {
                title: card.title,
                detail,
            })
        }
    };
    Some(Prepared {
        refusal,
        card,
        lookup,
    })
}

/// The cleaned name a plugin read in its object phase, `None` when the answer
/// is unreadable or holds no visible character.
pub(crate) fn object_name(value: Value) -> Option<String> {
    let answer: ObjectAnswer = serde_json::from_value(value).ok()?;
    jarvis_protocol::connection::cleaned(&answer.name)
}

/// The home line a plugin prepared; `Ok(None)` when it has none to show, an
/// error when its answer cannot be read.
pub(crate) fn home_line(value: Value) -> Result<Option<HomeLine>, &'static str> {
    let answer: HomeAnswer = serde_json::from_value(value)
        .map_err(|_unreadable| "the home line answer cannot be read")?;
    Ok(answer.line)
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CallCard, CallRefusal, CardDetail, Localized, ObjectKind};
    use serde_json::json;

    use super::{card, home_line, object_name};

    #[test]
    fn reads_a_card_refusal_and_lookup() {
        let prepared = card(json!({
            "refusal": { "when": "before_card", "reason": "unknown argument" },
            "card": { "title": "Rename “a.txt”", "detail": { "kind": "text", "text": "New name: b.txt" } },
            "lookup": { "tool": "get_file_metadata", "kind": "file" },
        }))
        .expect("a prepared card");
        assert_eq!(
            prepared.refusal,
            Some(CallRefusal::BeforeCard("unknown argument".to_owned()))
        );
        assert_eq!(
            prepared.card,
            Some(CallCard {
                title: "Rename “a.txt”".to_owned(),
                detail: CardDetail::Text("New name: b.txt".to_owned()),
            })
        );
        let lookup = prepared.lookup.expect("a lookup");
        assert_eq!(lookup.name, "get_file_metadata");
        assert_eq!(lookup.kind, ObjectKind::File);
    }

    #[test]
    fn refuses_unknown_keys_and_shapes_the_card_cannot_read() {
        for bad in [
            json!({ "extra": true }),
            json!({ "card": { "title": "x", "detail": { "kind": "empty", "extra": 1 } } }),
            json!({ "card": { "title": "x", "detail": { "kind": "empty", "text": "y" } } }),
            json!({ "card": { "title": " ", "detail": { "kind": "empty" } } }),
            json!({ "card": { "title": "x", "detail": { "kind": "text" } } }),
            json!({ "refusal": { "when": "sometimes", "reason": "x" } }),
            json!({ "refusal": { "when": "always", "reason": " " } }),
            json!({ "lookup": { "tool": " ", "kind": "file" } }),
            json!({ "lookup": { "tool": "t", "kind": "folder" } }),
        ] {
            assert_eq!(card(bad.clone()), None, "{bad}");
        }
    }

    #[test]
    fn reads_an_object_name_and_strict_home_line() {
        assert_eq!(
            object_name(json!({ "name": " Contrat.pdf " })).as_deref(),
            Some("Contrat.pdf")
        );
        assert_eq!(object_name(json!({ "name": " ", "extra": 1 })), None);
        assert_eq!(object_name(json!({ "name": "\u{200b}" })), None);

        assert_eq!(home_line(json!({})), Ok(None));
        assert_eq!(home_line(json!({ "line": null })), Ok(None));
        let line = json!({
            "line": {
                "lead": { "en": "14:00", "fr": "14:00" },
                "text": { "en": "Dentist", "fr": "Dentiste" },
                "untilMs": 42,
            }
        });
        assert_eq!(
            home_line(line),
            Ok(Some(jarvis_protocol::HomeLine {
                lead: Some(Localized::en_fr("14:00", "14:00")),
                text: Localized::en_fr("Dentist", "Dentiste"),
                until_ms: Some(jarvis_protocol::Timestamp::new(42)),
                open: None,
            }))
        );
        assert!(home_line(json!({ "line": null, "extra": 1 })).is_err());
    }
}

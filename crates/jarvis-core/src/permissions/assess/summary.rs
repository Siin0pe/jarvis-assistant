//! The sentence of a planned call, from its tool's `summary` template
//! (ADR-0007, ADR-0010): « Supprimer {/path} » becomes « Supprimer
//! C:\Users\me\a.txt » on the plan and the card, and « Supprimer a.txt »
//! in the sentence Jarvis says.

use serde_json::Value;

/// `template` with each `{/pointer}` replaced by that argument: a string as
/// it is, any other value as JSON, a missing one as nothing.
pub(super) fn fill(template: &str, arguments: &Value) -> String {
    fill_with(template, arguments, |_, text| text.to_owned())
}

/// `template` filled as [`fill`] does, for the voice: an argument at one of
/// the `paths` pointers is said by its last name, the file or the folder.
pub(super) fn spoken(template: &str, arguments: &Value, paths: &[String]) -> String {
    fill_with(template, arguments, |pointer, text| {
        if paths.iter().any(|path| path == pointer) {
            last_name(text).to_owned()
        } else {
            text.to_owned()
        }
    })
}

/// `template` filled as [`fill`] does, for a receipt (ADR-0132): a path is
/// shown by its last name, with its folder when the tool takes several (a
/// move keeps the file's name). An argument that may be a path without being
/// declared one, an Office document's, is shortened when it is a full path.
pub(in crate::permissions) fn brief(template: &str, arguments: &Value, paths: &[String]) -> String {
    fill_with(template, arguments, |pointer, text| {
        if !paths.iter().any(|path| path == pointer) && !is_full_path(text) {
            return text.to_owned();
        }
        let name = last_name(text);
        match text.trim_end_matches(['/', '\\']).strip_suffix(name) {
            Some(folder) if paths.len() > 1 && !last_name(folder).is_empty() => {
                format!("{}/{name}", last_name(folder))
            }
            _ => name.to_owned(),
        }
    })
}

/// Whether `text` is written as a path from a root, on any system.
fn is_full_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with(['/', '\\'])
        || (bytes.first().is_some_and(u8::is_ascii_alphabetic)
            && bytes.get(1) == Some(&b':')
            && matches!(bytes.get(2), Some(b'/' | b'\\')))
}

/// The last name of `path`, the file or the folder, whichever separator the
/// system writes: `C:\Users\me\a.txt` and `/home/me/a.txt` both give
/// `a.txt`. A root, with no name, stays as it is.
pub(super) fn last_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

/// `template` with each `{/pointer}` replaced by `string(pointer, text)` for
/// a string argument, any other value as JSON, a missing one as nothing.
fn fill_with(template: &str, arguments: &Value, string: impl Fn(&str, &str) -> String) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        filled.push_str(&rest[..open]);
        let pointer = &rest[open + 1..close];
        match arguments.pointer(pointer) {
            Some(Value::String(text)) => filled.push_str(&string(pointer, text)),
            Some(other) => filled.push_str(&other.to_string()),
            None => {}
        }
        rest = &rest[close + 1..];
    }
    filled.push_str(rest);
    filled
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{brief, fill, spoken};

    #[test]
    fn a_receipt_shortens_its_paths_and_keeps_the_folders_of_a_move() {
        let moved =
            json!({ "from": r"C:\Users\me\Downloads\a.pdf", "to": "/home/me/Documents/a.pdf" });
        let paths = ["/from".to_owned(), "/to".to_owned()];
        assert_eq!(
            brief("{/from} vers {/to}", &moved, &paths),
            "Downloads/a.pdf vers Documents/a.pdf"
        );
        assert_eq!(brief("{/to}", &moved, &paths[1..]), "a.pdf");
        for (document, shown) in [
            (r"C:\Users\me\notes.docx", "notes.docx"),
            ("/home/me/notes.docx", "notes.docx"),
            ("Notes 1/2 - Word", "Notes 1/2 - Word"),
        ] {
            assert_eq!(
                brief("{/document}", &json!({ "document": document }), &[]),
                shown
            );
        }
        for root in ["/", r"C:\"] {
            let at_root = json!({ "from": root, "to": "a.pdf" });
            assert!(
                !brief("{/from} {/to}", &at_root, &paths).contains("//"),
                "{root}"
            );
        }
    }

    #[test]
    fn fills_a_template() {
        let arguments = json!({ "q": "météo", "n": 3 });
        assert_eq!(
            fill("Chercher « {/q} » ({/n})", &arguments),
            "Chercher « météo » (3)"
        );
        assert_eq!(fill("{/absent}!", &arguments), "!");
        assert_eq!(fill("no brace {", &arguments), "no brace {");
    }

    #[test]
    fn writes_a_boolean_object_or_null_as_json() {
        let arguments = json!({ "b": true, "o": { "a": 1 }, "z": null });
        assert_eq!(fill("{/b} {/o} {/z}", &arguments), "true {\"a\":1} null");
    }

    #[test]
    fn the_spoken_sentence_says_a_path_by_its_name_alone() {
        let paths = ["/path".to_owned(), "/to".to_owned()];
        for (path, name) in [
            (r"C:\Users\me\Documents\a.txt", "a.txt"),
            ("/home/me/Mes documents/a b.txt", "a b.txt"),
            (r"C:\Users\me\Projets\", "Projets"),
            ("/", "/"),
        ] {
            let arguments = json!({ "path": path, "to": "/home/me/b", "q": "x/y" });
            assert_eq!(
                spoken("Supprimer {/path}", &arguments, &paths),
                format!("Supprimer {name}")
            );
            // Only the paths: any other argument is said as it is written.
            assert_eq!(
                spoken("Copier « {/q} » vers {/to}", &arguments, &paths),
                "Copier « x/y » vers b"
            );
        }
        // The card keeps the whole path.
        let arguments = json!({ "path": "/home/me/a.txt" });
        assert_eq!(
            fill("Supprimer {/path}", &arguments),
            "Supprimer /home/me/a.txt"
        );
    }

    #[test]
    fn fills_each_placeholder_in_its_place() {
        let arguments = json!({ "x": "un" });
        assert_eq!(fill("{/x} puis {/x}", &arguments), "un puis un");
        assert_eq!(fill("", &arguments), "");
        // A brace never closed stays as it was written.
        assert_eq!(fill("début {/x", &arguments), "début {/x");
    }
}

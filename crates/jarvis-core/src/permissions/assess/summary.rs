//! The sentence of a planned call, from its tool's `summary` template
//! (ADR-0007, ADR-0010): « Supprimer {/path} » becomes « Supprimer
//! C:\Users\me\a.txt » on the plan and the card.

use serde_json::Value;

/// `template` with each `{/pointer}` replaced by that argument: a string as
/// it is, any other value as JSON, a missing one as nothing.
pub(super) fn fill(template: &str, arguments: &Value) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        filled.push_str(&rest[..open]);
        let pointer = &rest[open + 1..close];
        match arguments.pointer(pointer) {
            Some(Value::String(text)) => filled.push_str(text),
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

    use super::*;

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
}

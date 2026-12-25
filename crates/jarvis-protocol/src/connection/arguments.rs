//! The rules on the texts of a translated action's arguments, which its card
//! shows (ADR-0148).

pub(super) fn not_blank(argument: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("`{argument}` cannot be empty or only spaces"));
    }
    Ok(())
}

pub(super) fn one_line(argument: &str, value: &str) -> Result<(), String> {
    if value.contains(['\n', '\r']) {
        return Err(format!("`{argument}` is one line"));
    }
    Ok(())
}

/// Tabs and repeated spaces can push what follows them to the next line of the
/// card, where it reads as another field.
pub(super) fn unpadded(argument: &str, value: &str) -> Result<(), String> {
    let mut after_space = false;
    for ch in value.chars() {
        if ch == '\t' || (after_space && ch.is_whitespace()) {
            return Err(format!("`{argument}` has no tab and no repeated space"));
        }
        after_space = ch.is_whitespace();
    }
    Ok(())
}

/// An empty `replace` is allowed: the card says it. A `find` of several
/// lines could pass on the card for the new text.
pub(super) fn replacement(find: &str, replace: &str) -> Result<(), String> {
    not_blank("find", find)?;
    one_line("find", find)?;
    if !replace.is_empty() {
        not_blank("replace", replace)?;
    }
    Ok(())
}

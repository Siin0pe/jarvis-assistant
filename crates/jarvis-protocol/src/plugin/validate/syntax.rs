//! The syntax of the strings a manifest carries: names, hosts, colours,
//! shortcuts, paths and templates, as the validation rules read them.

use crate::plugin::manifest_error::ManifestError;

/// Text with `{/pointer}` placeholders: braces balanced, never nested,
/// each holding a JSON pointer.
pub(super) fn is_template(s: &str) -> bool {
    let mut rest = s;
    while let Some(open) = rest.find(['{', '}']) {
        if rest[open..].starts_with('}') {
            return false;
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return false;
        };
        let pointer = &after[..close];
        if !pointer.starts_with('/') || pointer.contains('{') {
            return false;
        }
        rest = &after[close + 1..];
    }
    true
}

/// The keys the shell can register, and only those (`shortcuts/keys.rs`,
/// `global-hotkey`'s spellings): a test of the shell compares the two.
pub(super) fn is_shortcut(keys: &str) -> bool {
    let parts: Vec<&str> = keys.split('+').collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return false;
    };
    let mut seen = Vec::new();
    for modifier in modifiers {
        if !["Ctrl", "Alt", "Shift", "Super"].contains(modifier) || seen.contains(modifier) {
            return false;
        }
        seen.push(modifier);
    }
    // `F1` to `F24`, written without a leading zero.
    let function = key
        .strip_prefix('F')
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    let character = key.len() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let has = |modifier: &'static str| seen.contains(&modifier);
    // A key alone, or with Shift alone, would be taken from what is typed.
    let modified = has("Ctrl") || has("Alt") || has("Super");
    // Windows reads Ctrl+Alt on a character key as AltGr.
    let alt_gr = character && has("Ctrl") && has("Alt") && !has("Super");
    (character || function || *key == "Space") && modified && !alt_gr
}

pub(super) fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A host name as RFC 1123 (§2.1) writes it, in lowercase: dot-separated
/// labels of letters, digits and inner hyphens, 63 bytes each, 253 in all.
/// No scheme, port, path or IP literal: the settings show it as written.
/// A name whose last label is a number is read as an IPv4 address (WHATWG
/// URL, « ends in a number »: `127.1`, `0x7f000001`); IPv6 has colons.
pub(super) fn is_host(s: &str) -> bool {
    let last = s.rsplit('.').next().unwrap_or(s);
    let number = match last.strip_prefix("0x") {
        Some(hex) => hex.bytes().all(|b| b.is_ascii_hexdigit()),
        None => !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()),
    };
    !number
        && s.len() <= 253
        && s.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Whether a name may be made of dotted parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dots {
    /// One slug: a binary, an id, a setting key.
    Refused,
    /// Slugs joined by `.`: a tool name such as `files.delete`.
    Allowed,
}

pub(super) fn name_check(
    field: &'static str,
    value: &str,
    dots: Dots,
) -> Result<(), ManifestError> {
    let ok = value.split('.').all(is_slug) && (dots == Dots::Allowed || !value.contains('.'));
    if ok {
        Ok(())
    } else {
        Err(ManifestError::BadName {
            field,
            value: value.to_owned(),
        })
    }
}

/// A relative path with `/` separators that stays inside the plugin folder.
/// Checked on the text, so the result does not depend on the build platform.
pub(super) fn relative(path: &str) -> Result<(), ManifestError> {
    let inside = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':'])
        && path.split('/').all(|segment| segment != "..");
    if inside {
        Ok(())
    } else {
        Err(ManifestError::BadPath(path.to_owned()))
    }
}

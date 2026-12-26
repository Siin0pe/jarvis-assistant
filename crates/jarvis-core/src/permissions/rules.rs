//! The rules of `permissions.toml` (spec §6.6): matching a call (ADR-0007,
//! ADR-0010). What « always allow » adds is in `always`.

use std::borrow::Cow;

use globset::{GlobBuilder, GlobMatcher};
use jarvis_protocol::{Decision, PermissionRule, ToolCall};
use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, is_nfc};

/// The rules of the settings, each glob compiled once, when the settings
/// change: matching a call compiles nothing.
#[derive(Debug, Clone, Default)]
pub(super) struct Rules(Vec<(PermissionRule, Option<GlobMatcher>)>);

impl Rules {
    /// Compiles `rules`.
    ///
    /// # Errors
    ///
    /// Why, for the first rule that could never match (its argument not a
    /// JSON pointer, only one of argument and pattern, a blank pattern),
    /// that names no tool, that asks on an argument, or whose pattern is not
    /// a valid glob: it is refused, not kept as a rule that silently matches
    /// nothing.
    pub(super) fn compile(rules: &[PermissionRule]) -> Result<Self, String> {
        rules
            .iter()
            .map(|rule| Ok((rule.clone(), matcher(rule)?)))
            .collect::<Result<_, String>>()
            .map(Self)
    }

    /// Adds `rule`, compiled.
    ///
    /// # Errors
    ///
    /// Why, as for [`compile`](Self::compile).
    pub(super) fn push(&mut self, rule: PermissionRule) -> Result<(), String> {
        let glob = matcher(&rule)?;
        self.0.push((rule, glob));
        Ok(())
    }

    /// The effect of the rules matching `call`, `None` when none does. A
    /// `deny` rule wins over an `ask` one, which wins over an `allow` one, a
    /// narrower one included: « Demander » asks every time (ADR-0084).
    pub(super) fn effect(&self, call: &ToolCall) -> Option<Decision> {
        self.0
            .iter()
            .filter(|(rule, glob)| matches(rule, glob.as_ref(), call))
            .map(|(rule, _)| rule.effect)
            .max_by_key(|effect| strength(*effect))
    }

    /// Whether a rule refuses every call of `tool`: a `deny` on the whole
    /// tool, « Jamais » in the settings (ADR-0084).
    pub(super) fn refuses_tool(&self, tool: &str) -> bool {
        self.0.iter().any(|(rule, _)| {
            rule.tool == tool && rule.argument.is_none() && rule.effect == Decision::Deny
        })
    }

    /// Whether a rule allows every call of `tool` without narrowing by
    /// argument: « Toujours » on the whole tool in « Fonctions » (ADR-0084,
    /// ADR-0151).
    pub(super) fn allows_whole_tool(&self, tool: &str) -> bool {
        self.0.iter().any(|(rule, _)| {
            rule.tool == tool && rule.argument.is_none() && rule.effect == Decision::Allow
        })
    }
}

/// How strongly `effect` holds against another matching rule: `deny`, then
/// `ask`, then `allow`.
const fn strength(effect: Decision) -> u8 {
    match effect {
        Decision::Allow => 0,
        Decision::Ask => 1,
        Decision::Deny => 2,
    }
}

/// The compiled glob of `rule`, `None` for a rule on a whole tool, once the
/// rule's shape is checked. `*`
/// stays within one folder; `**` crosses folders. A `deny` rule ignores
/// case, as Windows and macOS do, so `C:\SECRET` does not escape a rule on
/// `C:\Secret`, and compares in NFC, as macOS takes an accent composed or
/// not for one name; an `allow` rule keeps both, so a spelling it
/// does not match is asked rather than allowed.
fn matcher(rule: &PermissionRule) -> Result<Option<GlobMatcher>, String> {
    // These messages are logged and shown at start: the tool alone names the
    // rule, never its argument or pattern, a path or an address.
    rule.check().map_err(|err| err.to_string())?;
    rule.pattern
        .as_deref()
        .map(|pattern| {
            GlobBuilder::new(&spelling(rule, pattern))
                .literal_separator(true)
                .case_insensitive(rule.effect == Decision::Deny)
                .build()
                .map(|glob| glob.compile_matcher())
                // `globset`'s error quotes the pattern.
                .map_err(|_quotes_it| format!("rule for {}: invalid glob", rule.tool))
        })
        .transpose()
}

/// Whether `rule` applies to `call`: same tool, and the argument it names,
/// if it names one, as [`applies_to`] reads it. An argument the call leaves
/// out holds nothing a rule applies to.
fn matches(rule: &PermissionRule, glob: Option<&GlobMatcher>, call: &ToolCall) -> bool {
    if rule.tool != call.tool {
        return false;
    }
    match (&rule.argument, glob) {
        (None, None) => true,
        (Some(argument), Some(glob)) => applies_to(rule, glob, argument, &call.arguments),
        // Never compiled: an incomplete rule is refused before.
        _ => false,
    }
}

/// Whether `rule`, of glob `glob`, applies to what `pointer` names in
/// `arguments`. An `allow` rule applies to a string its glob matches, found
/// as RFC 6901 finds it, and to nothing else. A `deny` rule fails closed, as
/// [`denies`] reads it.
fn applies_to(rule: &PermissionRule, glob: &GlobMatcher, pointer: &str, arguments: &Value) -> bool {
    let named = |text: &str| glob.is_match(spelling(rule, text).as_ref());
    if rule.effect == Decision::Deny {
        denies(arguments, pointer, &named)
    } else {
        arguments
            .pointer(pointer)
            .and_then(Value::as_str)
            .is_some_and(named)
    }
}

/// Whether a `deny` rule applies to what is left of its `pointer` in `value`
/// (ADR-0058). At the argument it names, it reads a list element by element,
/// and applies unless everything it reads is a string it does not name.
/// On the way there, it follows a list by index, or by name
/// through each of its elements, and applies to what it cannot follow: a
/// value that is no object, or a list in a list. An argument left
/// out holds nothing to read.
fn denies(value: &Value, pointer: &str, named: &impl Fn(&str) -> bool) -> bool {
    let Some(rest) = pointer.strip_prefix('/') else {
        // A number, a bool, `null`, an object or a list in a list: not a
        // string, so never read as one the rule does not name.
        let denied = |value: &Value| value.as_str().is_none_or(named);
        return match value {
            Value::Array(items) => items.iter().any(denied),
            value => denied(value),
        };
    };
    let (token, rest) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let key = token.replace("~1", "/").replace("~0", "~");
    match value {
        Value::Object(fields) => fields
            .get(&key)
            .is_some_and(|field| denies(field, rest, named)),
        Value::Array(items) => match index(&key) {
            Some(at) => items.get(at).is_some_and(|item| denies(item, rest, named)),
            None => items
                .iter()
                .any(|item| item.is_array() || denies(item, pointer, named)),
        },
        _ => true,
    }
}

/// The list index `token` writes (RFC 6901): digits without a leading zero.
fn index(token: &str) -> Option<usize> {
    let digits = token.bytes().all(|b| b.is_ascii_digit());
    (digits && (token == "0" || !token.starts_with('0')))
        .then(|| token.parse().ok())
        .flatten()
}

/// `text` as `rule` compares it: in NFC for a `deny` rule, as it is for an
/// `allow` one (see [`matcher`]).
fn spelling<'a>(rule: &PermissionRule, text: &'a str) -> Cow<'a, str> {
    if rule.effect == Decision::Deny && !is_nfc(text) {
        Cow::Owned(text.nfc().collect())
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
pub(super) mod tests;

//! What the cards of the translated actions share (ADR-0148): what they can
//! show of a text, how they say a replacement, and how one rewrites its step.

use std::collections::HashMap;

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use jarvis_protocol::connection::reorders_text;
use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};

/// Refuses characters the card cannot show honestly: control characters other
/// than newlines and tabs, line/paragraph separators, bidi reordering marks
/// and invisible characters. Emoji joiners and variation selectors pass, but
/// not alone: a text made of them would show as nothing.
pub(super) fn check_shown(text: &str) -> Result<(), String> {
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
    if !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_whitespace() || is_invisible(ch))
    {
        return Err("a text holds only hidden characters".to_owned());
    }
    Ok(())
}

/// Unicode's `Default_Ignorable_Code_Point`: drawn as nothing.
fn is_invisible(ch: char) -> bool {
    CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(ch)
}

/// Both texts of a replacement, the new one said empty when it is.
pub(super) fn replacement(find: &str, replace: &str, lang: Lang) -> String {
    match (replace.is_empty(), lang) {
        (true, Lang::Fr) => format!("Remplacer : {find}\nPar : (vide)"),
        (false, Lang::Fr) => format!("Remplacer : {find}\nPar : {replace}"),
        (true, Lang::En) => format!("Replace: {find}\nWith: (empty)"),
        (false, Lang::En) => format!("Replace: {find}\nWith: {replace}"),
    }
}

/// Rewrites each connection's step of `calls` whose object Google named in
/// `objects`, and its spoken sentence in `said` (same order), with the
/// sentence and the detail `wording` gives for it.
pub(super) fn word_each(
    calls: &mut [PlannedCall],
    said: &mut [String],
    objects: &HashMap<ToolCallId, String>,
    wording: impl Fn(&ToolCall, &str) -> Option<(String, String)>,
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
        let Some((title, detail)) = wording(&planned.call, name) else {
            continue;
        };
        planned.value = Some(detail);
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

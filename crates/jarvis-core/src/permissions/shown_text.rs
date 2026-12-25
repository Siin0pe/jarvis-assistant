//! What the cards of the translated actions can show of a text, and how they
//! say a replacement (ADR-0148).

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use jarvis_protocol::Lang;
use jarvis_protocol::connection::reorders_text;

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
    if !text.is_empty() && text.chars().all(|ch| ch.is_whitespace() || is_invisible(ch)) {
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

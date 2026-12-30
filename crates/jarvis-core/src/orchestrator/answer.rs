//! The text of a turn's answer as it goes out in `turn.delta`s: a piece
//! written after a tool call starts on a line of its own, and its length is
//! counted as the HUD counts it, so a sentence the voice reads is placed in
//! the text the HUD shows (`speech.sentence`).

/// The answer's text around the turn's actions: a piece written after a
/// tool call starts on a line of its own, so the text before the call and
/// the text after it never run together, on screen, in the history or in a
/// snapshot (all read the deltas).
#[derive(Debug, Default, Clone)]
pub(super) struct AnswerText {
    /// Text was written in this turn.
    written: bool,
    /// A call came after the last text written.
    acted: bool,
    /// The length of the text sent so far, in UTF-16 code units.
    length: u32,
}

impl AnswerText {
    /// A call of the turn, requested or refused.
    pub(super) fn acted(&mut self) {
        self.acted = self.written;
    }

    /// A delta as it goes to the answer: after a call, on a new line.
    pub(super) fn text(&mut self, text: String) -> String {
        if text.is_empty() {
            return text;
        }
        let text = if self.acted && !text.starts_with('\n') {
            format!("\n{text}")
        } else {
            text
        };
        self.written = true;
        self.acted = false;
        self.length = self.length.saturating_add(utf16_len(&text));
        text
    }

    /// The length of the answer so far, in UTF-16 code units (JavaScript's
    /// `length`), as `speech.sentence` places a sentence.
    pub(super) fn length(&self) -> u32 {
        self.length
    }
}

/// The length of `text` in UTF-16 code units; `u32::MAX` past it.
pub(super) fn utf16_len(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::AnswerText;

    #[test]
    fn the_length_counts_as_javascript_does() {
        let mut answer = AnswerText::default();
        answer.text("Il fait 20 °C à Paris.".to_owned());
        // « 🙂 » is two UTF-16 code units, as JavaScript's `length` counts.
        answer.text(" 🙂".to_owned());
        assert_eq!(answer.length(), 22 + 3);
    }

    #[test]
    fn a_piece_after_a_call_starts_a_line_and_counts_it() {
        let mut answer = AnswerText::default();
        answer.text("Je regarde.".to_owned());
        answer.acted();
        assert_eq!(answer.text("Voilà.".to_owned()), "\nVoilà.");
        assert_eq!(answer.length(), 11 + 7);
    }

    #[test]
    fn a_call_before_any_text_adds_no_line() {
        let mut answer = AnswerText::default();
        answer.acted();
        assert_eq!(answer.text("Voilà.".to_owned()), "Voilà.");
    }
}

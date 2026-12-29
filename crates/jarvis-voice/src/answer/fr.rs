//! French spellings of « oui » and « non », and the words `voice.final`
//! carries for them.

use jarvis_protocol::stop_words::STOP;

use super::short::ShortAnswer;

/// Spellings of « oui », as [`crate::words::normalize_words`] writes them.
pub(super) const YES: &[&str] = &["oui", "ouais", "ouai", "ouaip", "ouii"];

/// Spellings of « non ».
pub(super) const NO: &[&str] = &["non", "nan", "nono"];

/// The word of each answer in French.
pub(super) const fn word(answer: ShortAnswer) -> &'static str {
    match answer {
        ShortAnswer::Yes => "oui",
        ShortAnswer::No => "non",
        ShortAnswer::Stop => STOP,
    }
}

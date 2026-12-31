//! The direct commands the core handles itself, in French and English, on
//! fixed word families.

/// A command recognized in an utterance by [`DirectCommand::recognize`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectCommand {
    /// « stop » alone, repeated or with Jarvis's name: stop the voice and
    /// the running turn (EF-05), with no word said after. The follow-up
    /// window and the session stay open.
    Interrupt,
    /// « oui », « yes »: accept the pending card.
    Yes,
    /// « non », « no »: refuse the pending card.
    No,
}

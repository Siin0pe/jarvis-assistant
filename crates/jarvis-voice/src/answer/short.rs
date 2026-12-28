//! The short answer and the voice's state that decides when it counts.

/// A short answer said alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortAnswer {
    /// « oui », « yes ».
    Yes,
    /// « non », « no ».
    No,
    /// « stop »: cuts Jarvis.
    Stop,
}

/// Whether Jarvis's voice is playing, for [`ShortAnswer::counts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JarvisVoice {
    /// The voice is playing a sentence.
    Speaking,
    /// The voice has finished, was cut or never started.
    Finished,
}

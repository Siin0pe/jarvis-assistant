//! What a stop phrase does, heard over Jarvis's voice.

/// « stop », the word `voice.final` carries for a stop.
pub const STOP: &str = "stop";

/// « arrête », kept as it is in `voice.final` when a stop is said only so.
pub const ARRETE: &str = "arrête";

/// What a stop phrase does, heard over Jarvis's voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverVoice {
    /// Cuts him, said alone.
    Cuts,
    /// Counts as « stop » in a short answer read whole, never in the one
    /// word the echo filter reads: Jarvis may say it himself.
    CutsReadWhole,
    /// Counts as « stop » while Jarvis speaks, in a short answer read whole
    /// and alone after his echo, only when Jarvis did not say it or start a
    /// word with it: « attends », « tais-toi », « chut ».
    CutsUnsaid,
    /// Does not cut him on its own: it can be his echo, or it is a phrase of
    /// several words.
    NoCut,
}

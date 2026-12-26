//! What a player is asked to do.

/// A command for a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Play what is paused.
    Play,
    /// Pause what plays.
    Pause,
    /// Skip to the next song.
    Next,
    /// Go back to the previous song, or to the start of this one.
    Previous,
}

impl Action {
    /// The action in a sentence, after « to ».
    pub(crate) const fn as_said(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Pause => "pause",
            Self::Next => "skip to the next song",
            Self::Previous => "go back to the previous song",
        }
    }
}

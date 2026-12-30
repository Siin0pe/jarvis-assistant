//! Why a music command was not done.

use crate::action::Action;

/// A refused or failed command, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MusicError {
    /// No application has anything to play.
    #[error(
        "no player is open, so nothing was changed: tell the user to open one and start something"
    )]
    NoPlayer,
    /// No open player has this name; `open` holds those that are.
    #[error(
        "no open player is named {name:?}, so nothing was changed. Open players: {}. A site such \
         as YouTube plays in the browser: if one of these is meant, call again with its name",
        open.join(", ")
    )]
    NotOpen {
        /// The name asked for.
        name: String,
        /// The open players.
        open: Vec<String>,
    },
    /// The command could be for any of these players.
    #[error(
        "several players could be meant, so nothing was changed. Players: {}",
        .0.join(", ")
    )]
    Several(Vec<String>),
    /// Asked to play while something plays already; `paused` holds what
    /// could be played besides.
    #[error(
        "{} already playing, so nothing was changed. Paused: {}. If the user means a paused one, \
         call again with its name",
        playing.join(", "),
        paused.join(", ")
    )]
    AlreadyPlaying {
        /// The players that play.
        playing: Vec<String>,
        /// Those that are paused.
        paused: Vec<String>,
    },
    /// The player closed between its listing and the command.
    #[error("{0} was just closed, so it was not asked")]
    Closed(String),
    /// The player took the command, then went away.
    #[error("{0} was asked, then closed: say it may not have worked")]
    Gone(String),
    /// The player took the command, then the system did not give it.
    #[error("{0} was asked, but could not be read after: say it may not have worked")]
    Unread(String),
    /// The player does not take this command now, as Spotify in an
    /// advertisement.
    #[error("{player} does not allow to {} now", action.as_said())]
    NotAllowed {
        /// The player asked.
        player: String,
        /// What it was asked.
        action: Action,
    },
    /// The player took the command and shows no change.
    #[error("{player} was asked to {} but shows no change: say it may not have worked", action.as_said())]
    NoChange {
        /// The player asked.
        player: String,
        /// What it was asked.
        action: Action,
    },
    /// The system or the player did not answer in time.
    #[error("the player does not answer: say it may not have worked")]
    NoAnswer,
    /// The system does not give its players.
    #[error("the players of this computer could not be reached: {0}")]
    System(String),
}

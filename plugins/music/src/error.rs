//! Why a music command was not done.

use std::fmt;

use serde_json::{Value, json};

use crate::action::Action;

/// A refused or failed command, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicError {
    /// No application has anything to play.
    NoPlayer,
    /// No open player has this name; `open` holds those that are.
    NotOpen {
        /// The name asked for.
        name: String,
        /// The open players.
        open: Vec<String>,
    },
    /// The command could be for any of these players.
    Several(Vec<String>),
    /// Asked to play while something plays already; `paused` holds what
    /// could be played besides.
    AlreadyPlaying {
        /// The players that play.
        playing: Vec<String>,
        /// Those that are paused.
        paused: Vec<String>,
    },
    /// The player closed between its listing and the command.
    Closed(String),
    /// The player took the command, then went away.
    Gone(String),
    /// The player took the command, then the system did not give it.
    Unread(String),
    /// The player does not take this command now, as Spotify in an
    /// advertisement.
    NotAllowed {
        /// The player asked.
        player: String,
        /// What it was asked.
        action: Action,
    },
    /// The player took the command and shows no change.
    NoChange {
        /// The player asked.
        player: String,
        /// What it was asked.
        action: Action,
    },
    /// The system or the player did not answer in time.
    NoAnswer,
    /// The system does not give its players.
    System(String),
}

impl MusicError {
    /// The facts the model reads. `done` is `"unknown"` once a player was
    /// asked and showed nothing.
    fn facts(&self) -> Value {
        match self {
            Self::NoPlayer => json!({ "done": false, "reason": "no_player" }),
            Self::NotOpen { name, open } => json!({
                "done": false, "reason": "no_player_named", "name": name, "players": open,
            }),
            Self::Several(players) => json!({
                "done": false, "reason": "several_players", "players": players,
            }),
            Self::AlreadyPlaying { playing, paused } => json!({
                "done": false, "reason": "already_playing", "playing": playing, "paused": paused,
            }),
            Self::Closed(player) => json!({
                "done": false, "reason": "closed_before_asked", "player": player,
            }),
            Self::Gone(player) => json!({
                "done": "unknown", "reason": "closed_after_asked", "player": player,
            }),
            Self::Unread(player) => json!({
                "done": "unknown", "reason": "not_read_after_asked", "player": player,
            }),
            Self::NotAllowed { player, action } => json!({
                "done": false, "reason": "not_allowed", "player": player,
                "action": action.as_said(),
            }),
            Self::NoChange { player, action } => json!({
                "done": "unknown", "reason": "no_change", "player": player,
                "action": action.as_said(),
            }),
            Self::NoAnswer => json!({ "done": "unknown", "reason": "no_answer" }),
            Self::System(detail) => json!({
                "done": false, "reason": "players_unreachable", "detail": detail,
            }),
        }
    }
}

impl fmt::Display for MusicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.facts(), f)
    }
}

impl std::error::Error for MusicError {}

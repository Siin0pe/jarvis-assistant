//! `jarvis.music`: the music plugin's MCP server.
//!
//! It drives the player the user already has open (Spotify, a browser…)
//! through the media controls of the system, which need no account: play,
//! pause, next, previous, and the title playing. It never looks for a song:
//! the system's controls have no search (ADR-0158).
//!
//! ```
//! let _server = jarvis_music::MusicServer::system();
//! ```

#![forbid(unsafe_code)]

mod action;
mod command;
mod error;
mod player;
mod players;
mod server;

pub use action::Action;
pub use error::MusicError;
pub use player::{Player, State, Track};
pub use players::{Changes, Followed, Players, SystemPlayers};
pub use server::MusicServer;

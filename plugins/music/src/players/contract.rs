//! What the plugin needs from the system: the open players, a command sent to
//! one, and word that something changed.

use std::future::Future;

use crate::action::Action;
use crate::error::MusicError;
use crate::player::Player;

/// The players of the computer.
pub trait Players: Send + Sync + 'static {
    /// Word that a player changed.
    type Changes: Changes;

    /// The open players, the first being the one that plays, or else the one
    /// the system puts forward.
    ///
    /// # Errors
    ///
    /// The system does not give them.
    fn open(&self) -> impl Future<Output = Result<Vec<Player>, MusicError>> + Send;

    /// Starts to follow the changes.
    ///
    /// # Errors
    ///
    /// The system does not give them.
    fn changes(&self) -> impl Future<Output = Result<Self::Changes, MusicError>> + Send;

    /// Asks `player` for `action`. The player took it when this returns; what
    /// it does of it is read after.
    ///
    /// # Errors
    ///
    /// The player was closed, or does not allow it now.
    fn ask(
        &self,
        player: &Player,
        action: Action,
    ) -> impl Future<Output = Result<(), MusicError>> + Send;
}

/// The changes of the players, from the moment they are followed.
pub trait Changes: Send {
    /// Waits for the next one. Cancel safe.
    fn next(&mut self) -> impl Future<Output = Followed> + Send;
}

/// What following the changes gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followed {
    /// Something changed: read the players again.
    Changed,
    /// The system says no more.
    Ended,
}

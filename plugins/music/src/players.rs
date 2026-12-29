//! The players of the computer: what the plugin asks of them, and the
//! system's.

mod contract;
#[cfg(test)]
pub(crate) mod fake;
mod system;

pub use contract::{Changes, Followed, Players};
pub use system::SystemPlayers;

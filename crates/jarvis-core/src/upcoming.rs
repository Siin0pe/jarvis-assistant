//! What comes next (JAR-543, JAR-633, ADR-0151): each running plugin pushes
//! its nearest item, each permitted connected source is read in the
//! background, and the nearest of them is published (`upcoming.changed`) when
//! it changes. The core names no source: a title is only shown, never logged.

mod board;
mod ports;
mod watch;

pub(crate) use board::LATEST_MS;
pub use board::Upcoming;
pub use ports::UpcomingReader;
pub use watch::{HiddenFlag, REFRESH_EVERY, UpcomingWatch};

#[cfg(test)]
mod tests;

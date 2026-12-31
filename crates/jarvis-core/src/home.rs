//! The lines under the clock (JAR-824, ADR-0210): each running plugin that
//! declares one pushes it, each permitted connected source is read in the
//! background, and the lines of the sources that hold one are published
//! (`home.changed`) in the order of the settings. The core names no source:
//! a line's text is only shown, never logged.

mod board;
mod ports;
mod watch;

pub use board::{HomeBoard, HomeDecl};
pub use ports::HomeReader;
pub use watch::{HiddenLines, HomeWatch, REFRESH_EVERY};

#[cfg(test)]
mod tests;

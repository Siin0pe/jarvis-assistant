//! Linux and macOS: Jarvis has a stderr, and `main` prints the error there.

/// Does nothing: `main` prints `error` to stderr.
pub fn show_start_failure(_error: &anyhow::Error) {}

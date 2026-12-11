//! The logger's error. A leaf: it names `tracing_subscriber`, and nothing of
//! Jarvis, so the crate's shared error type names no crate that reaches
//! outside its module (docs/rules/code.md, « Edges hold the outside »).

/// Another logger already runs in this process.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct LoggerError(#[from] tracing_subscriber::util::TryInitError);

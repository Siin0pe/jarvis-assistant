//! Which lines are written: the filter of [`LEVEL_ENV`], and the turn's
//! span whatever it says.

use jarvis_protocol::TURN_SPAN;
use tracing::Metadata;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::{FilterFn, LevelFilter};

use crate::error::{Result, StorageError};

/// Environment variable holding the log filter, in `tracing-subscriber`'s
/// `EnvFilter` syntax (`debug`, `jarvis_core=trace,info`…). Unset or empty:
/// `info`. A bare word must be a level: a target takes its level explicitly
/// (`jarvis_core=trace`).
pub const LEVEL_ENV: &str = "RUST_LOG";

/// The filter of [`LEVEL_ENV`].
pub(super) fn filter_from_env() -> Result<EnvFilter> {
    match std::env::var(LEVEL_ENV) {
        Ok(directives) => filter(&directives),
        Err(std::env::VarError::NotPresent) => filter(""),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(StorageError::LogLevel("not valid Unicode".to_owned()))
        }
    }
}

/// Parses filter directives; empty means `info`. An unreadable directive is
/// an error, never silently dropped.
///
/// A bare word that is not a level is refused too: `EnvFilter` reads it as
/// a target with every level (`debg` turns on `trace` for a target named
/// `debg`), and the `info` default is then no longer added, so nothing
/// would be logged. A target takes its level explicitly:
/// `jarvis_core=trace`.
pub(super) fn filter(directives: &str) -> Result<EnvFilter> {
    // Split as `EnvFilter::builder().parse` does (tracing-subscriber 0.3.23,
    // `filter/env/builder.rs`), then trimmed as each directive is.
    if let Some(word) = directives.split(',').map(str::trim).find(|part| {
        !part.is_empty() && !part.contains(['=', '[']) && part.parse::<LevelFilter>().is_err()
    }) {
        return Err(StorageError::LogLevel(format!(
            "`{word}` is not a level; a target takes one explicitly, as in `{word}=debug`"
        )));
    }
    EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .parse(directives)
        .map_err(|err| StorageError::LogLevel(err.to_string()))
}

/// Enables the orchestrator's `turn` span, and nothing else, so that the
/// lines of a turn carry its `turn_id` under any filter (ENF-10, JAR-66).
///
/// `EnvFilter` drops a span below its level (`warn` drops an `info` span)
/// or outside its targets: `jarvis_model=debug` enables nothing else, not
/// even the default `info`. The span is opened at the `ERROR` level, which
/// the hint declares, so the most verbose level any line can have stays the
/// filter's own (under `RUST_LOG=info`, a `debug!` is still skipped where
/// it is called). The answer depends on the callsite only, and is cached
/// for each.
pub(super) fn turn_span() -> FilterFn<fn(&Metadata<'_>) -> bool> {
    fn is_turn_span(metadata: &Metadata<'_>) -> bool {
        metadata.is_span()
            && metadata.name() == TURN_SPAN
            && *metadata.level() == tracing::Level::ERROR
    }
    FilterFn::new(is_turn_span as fn(&Metadata<'_>) -> bool).with_max_level_hint(LevelFilter::ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_bare_word_that_is_not_a_level() {
        // `debg` was read as a target: the `info` default was dropped and
        // nothing was logged.
        for directives in ["debg", "infoo", "warn,debg", " debg ", "jarvis_core"] {
            assert!(
                matches!(filter(directives), Err(StorageError::LogLevel(_))),
                "{directives:?} was accepted"
            );
        }
        for directives in [
            "",
            "info",
            "DEBUG",
            "off",
            "jarvis_core=debug",
            "warn,jarvis_model=trace",
            "jarvis_core=",
            "[turn]=debug",
            "[turn{turn_id}]=trace",
            "jarvis_core[turn]=debug",
        ] {
            assert!(filter(directives).is_ok(), "{directives:?} was refused");
        }
    }
}

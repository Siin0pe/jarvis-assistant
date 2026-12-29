//! Which lines are written: the filter of [`LEVEL_ENV`], and the turn's
//! span whatever it says; never what a plugin's MCP library logs of its
//! peer's messages.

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
/// `debg`), and the `info` default is then left out, so nothing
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
/// lines of a turn carry its `turn_id` under any filter (ENF-10).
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

/// Lets through only the errors of `rmcp`, the plugins' MCP library,
/// whatever [`LEVEL_ENV`] says. rmcp 3.12 logs every notification it
/// receives at `info` (`?notification`, a plugin notice's text included),
/// its peer's error messages at `warn` and each request and response at
/// `debug`: a plugin's output, which may hold user content, never reaches
/// the logs (ADR-0013, ADR-0046). Its `error` lines name its own failures
/// (a closed sink, a join error).
pub(super) fn quiet_mcp() -> FilterFn<fn(&Metadata<'_>) -> bool> {
    fn allowed(metadata: &Metadata<'_>) -> bool {
        let target = metadata.target();
        let mcp = target == "rmcp" || target.starts_with("rmcp::");
        !mcp || *metadata.level() == tracing::Level::ERROR
    }
    // No limit of its own: without a hint, `And` and `Or` would give none
    // either, and every `debug!` of the process would be checked per
    // callsite instead of by its level (tracing-subscriber 0.3.23).
    FilterFn::new(allowed as fn(&Metadata<'_>) -> bool).with_max_level_hint(LevelFilter::TRACE)
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::Registry;
    use tracing_subscriber::filter::FilterExt;
    use tracing_subscriber::layer::Filter;

    use super::{LevelFilter, StorageError, filter, quiet_mcp, turn_span};

    #[test]
    fn the_mcp_filter_keeps_the_level_hint() {
        // Without its hint, every disabled `debug!` of the process went
        // through a callsite lookup.
        let combined = filter("").unwrap().and(quiet_mcp()).or(turn_span());
        assert_eq!(
            Filter::<Registry>::max_level_hint(&combined),
            Some(LevelFilter::INFO)
        );
    }

    #[test]
    fn refuses_a_bare_word_that_is_not_a_level() {
        // `EnvFilter` would read `debg` as a target and drop the `info`
        // default, so nothing would be logged.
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

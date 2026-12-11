//! The CLI's stderr logger: a `warn` default, `RUST_LOG` when set, and a
//! bare word of it refused as the application's logger refuses it.

use anyhow::{Context as _, Result, bail};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// Logs to stderr, at `warn` unless `RUST_LOG` says otherwise.
pub(crate) fn init() -> Result<()> {
    let directives = match std::env::var("RUST_LOG") {
        Ok(directives) => directives,
        Err(std::env::VarError::NotPresent) => String::new(),
        Err(std::env::VarError::NotUnicode(_not_unicode)) => bail!("RUST_LOG is not valid Unicode"),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter(&directives)?)
        .with_writer(std::io::stderr)
        .init();
    Ok(())
}

/// The filter of `RUST_LOG`, built as the application's logger builds it.
///
/// A bare word that is not a level is refused too: `EnvFilter` reads it as a
/// target with every level (`debg` turns on `trace` for a target named
/// `debg`), and the `warn` default is then no longer added, so nothing would
/// be logged (JAR-286; `crates/jarvis-storage/src/logs/filter.rs`). A target
/// takes its level explicitly: `jarvis_model=trace`.
fn filter(directives: &str) -> Result<EnvFilter> {
    // Split as `EnvFilter::builder().parse` does (tracing-subscriber
    // 0.3.23, `filter/env/builder.rs`), then trimmed as each directive is.
    if let Some(word) = directives.split(',').map(str::trim).find(|part| {
        !part.is_empty() && !part.contains(['=', '[']) && part.parse::<LevelFilter>().is_err()
    }) {
        bail!("`{word}` is not a level; a target takes one explicitly, as in `{word}=debug`");
    }
    EnvFilter::builder()
        .with_default_directive(LevelFilter::WARN.into())
        .parse(directives)
        .context("RUST_LOG is not a level or a target")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_rust_log_word_that_is_not_a_level_is_refused() {
        // `debg` was read as a target: the `warn` default was dropped and
        // nothing was logged.
        for directives in ["debg", "infoo", "warn,debg", " debg ", "jarvis_core"] {
            assert!(filter(directives).is_err(), "{directives:?} was accepted");
        }
        for directives in [
            "",
            "info",
            "DEBUG",
            "off",
            "jarvis_core=debug",
            "jarvis_core=",
            "warn,jarvis_model=trace",
            "[turn]=debug",
            "[turn{turn_id}]=trace",
            "jarvis_core[turn]=debug",
        ] {
            assert!(filter(directives).is_ok(), "{directives:?} was refused");
        }
    }
}

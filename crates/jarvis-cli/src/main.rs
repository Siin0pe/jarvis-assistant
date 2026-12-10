//! `jarvis`: the command-line client of the core, through its local pipe
//! (EF-16, spec §6.7).
//!
//! ```text
//! jarvis status
//! jarvis ask "…"
//! jarvis pause
//! jarvis stop
//! ```

use std::io::Write as _;
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};
use jarvis_cli::{Session, commands, transport};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// Ask Jarvis, or show what it is doing, from the terminal.
#[derive(Debug, Parser)]
#[command(name = "jarvis", version, about)]
struct Cli {
    /// What to do.
    #[command(subcommand)]
    action: Action,
}

/// The commands of EF-16.
#[derive(Debug, Subcommand)]
enum Action {
    /// Show Jarvis's state.
    Status,
    /// Ask Jarvis and print its answer as it streams.
    Ask {
        /// The request, as typed. Quote it if it has spaces.
        #[arg(required = true, num_args = 1..)]
        text: Vec<String>,
    },
    /// Stop listening and keep the conversation.
    Pause,
    /// Stop listening and close the conversation.
    Stop,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Err(err) = logs() {
        report(&err);
        return ExitCode::FAILURE;
    }
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            report(&err);
            ExitCode::FAILURE
        }
    }
}

/// Logs to stderr, at `warn` unless `RUST_LOG` says otherwise.
fn logs() -> Result<()> {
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

fn report(err: &anyhow::Error) {
    let mut stderr = std::io::stderr();
    if let Err(write) = writeln!(stderr, "jarvis: {err:#}") {
        tracing::debug!(error = %write, "the error cannot be written");
    }
}

async fn run(cli: Cli) -> Result<()> {
    let stream = transport::connect().await?;
    let mut session = Session::open(stream).await?;
    let mut out = std::io::stdout();
    match cli.action {
        Action::Status => {
            let state = commands::status(&mut session).await?;
            out.write_all(state.as_bytes())
                .context("the state cannot be written")?;
            out.flush().context("the state cannot be written")?;
        }
        Action::Ask { text } => {
            commands::ask(&mut session, &text.join(" "), &mut out).await?;
        }
        Action::Pause => {
            commands::pause(&mut session).await?;
            out.write_all(b"paused\n")
                .context("the answer cannot be written")?;
            out.flush().context("the answer cannot be written")?;
        }
        Action::Stop => {
            commands::stop(&mut session).await?;
            out.write_all(b"stopped\n")
                .context("the answer cannot be written")?;
            out.flush().context("the answer cannot be written")?;
        }
    }
    Ok(())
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

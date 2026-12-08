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

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand};
use jarvis_cli::{Session, commands, transport};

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

/// Logs to stderr, at `warn` unless `RUST_LOG` says otherwise; a word of
/// `RUST_LOG` that is not a level is refused, as the application's own
/// logger does.
fn logs() -> Result<()> {
    let filter = tracing_subscriber::EnvFilter::builder()
        .with_default_directive(tracing::Level::WARN.into())
        .from_env()
        .context("RUST_LOG is not a level or a target")?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    Ok(())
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

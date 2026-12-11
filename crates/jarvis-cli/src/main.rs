//! `jarvis`: the command-line client of the core, through its local pipe
//! (EF-16, spec §6.7).
//!
//! ```text
//! jarvis status
//! jarvis ask "…"
//! jarvis pause
//! jarvis stop
//! ```

#![forbid(unsafe_code)]
use std::io::Write as _;
use std::process::ExitCode;

use anyhow::{Context as _, Result};
use jarvis_cli::{Session, commands, transport};

mod args;
mod logs;
mod output;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = args::parse();
    if let Err(err) = logs::init() {
        output::report(&err);
        return ExitCode::FAILURE;
    }
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::report(&err);
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: args::Cli) -> Result<()> {
    let stream = transport::connect().await?;
    let mut session = Session::open(stream).await?;
    let mut out = std::io::stdout();
    match cli.action {
        args::Action::Status => {
            let state = commands::status(&mut session).await?;
            out.write_all(state.as_bytes())
                .context("the state cannot be written")?;
            out.flush().context("the state cannot be written")?;
        }
        args::Action::Ask { text } => {
            commands::ask(&mut session, &args::ask_text(&text), &mut out).await?;
        }
        args::Action::Pause => {
            commands::pause(&mut session).await?;
            out.write_all(output::paused().as_bytes())
                .context("the answer cannot be written")?;
            out.flush().context("the answer cannot be written")?;
        }
        args::Action::Stop => {
            commands::stop(&mut session).await?;
            out.write_all(output::stopped().as_bytes())
                .context("the answer cannot be written")?;
            out.flush().context("the answer cannot be written")?;
        }
    }
    Ok(())
}

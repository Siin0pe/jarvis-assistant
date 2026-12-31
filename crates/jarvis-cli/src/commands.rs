//! The four commands of EF-16, over a [`Session`]: `status`, `ask`,
//! `pause` and `stop`.
//!
//! `ask` sends the typed request only (`turn.submit` carries text alone),
//! prints the answer as the core streams it, and ends on the turn's
//! `turn.ended`. A turn that fails or is interrupted is an error, so the
//! exit code says that the answer is not complete.

use std::io::Write;

use anyhow::{Context, Result, bail};
use jarvis_protocol::{
    Command, CommandOutcome, CoreStatus, Event, ModelHealth, TurnStatus, VoiceHealth,
};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::client::Session;

/// Fetches the core's state and renders it for the terminal.
///
/// # Errors
///
/// When the core refuses `status`, closes the pipe, or answers another
/// command; a state the core cannot describe is an error, never a blank
/// line.
pub async fn status<S>(session: &mut Session<S>) -> Result<String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    match session.request(Command::Status).await? {
        CommandOutcome::Status { core } => Ok(printable(&render(&core))),
        CommandOutcome::Rejected { error } => Err(error.into()),
        CommandOutcome::Accepted
        | CommandOutcome::TurnStarted { .. }
        | CommandOutcome::ToolAnswered { .. }
        | CommandOutcome::Profiles { .. }
        | CommandOutcome::ProfileAdded { .. }
        | CommandOutcome::Plugins { .. }
        | CommandOutcome::Memory { .. }
        | CommandOutcome::Sessions { .. }
        | CommandOutcome::Session { .. }
        | CommandOutcome::Settings { .. }
        | CommandOutcome::AudioDevices { .. }
        | CommandOutcome::Voices { .. }
        | CommandOutcome::Onboarding { .. }
        | CommandOutcome::ModelsFolder { .. }
        | CommandOutcome::Connections { .. }
        | CommandOutcome::ConnectionCatalogue { .. }
        | CommandOutcome::Connection { .. }
        | CommandOutcome::ConnectionMetadata { .. }
        | CommandOutcome::ConnectionSearch { .. }
        | CommandOutcome::Accounts { .. }
        | CommandOutcome::PluginSettings { .. }
        | CommandOutcome::PermissionSettings { .. }
        | CommandOutcome::Shortcuts { .. }
        | CommandOutcome::Autostart { .. }
        | CommandOutcome::Screens { .. } => {
            bail!("the core answered status with another command's answer")
        }
    }
}

/// Asks `text`, writes the answer's deltas to `out` as they come, and ends
/// on the turn's `turn.ended`. A `oui` or `non` that answers an open card
/// prints `accepted` and ends: the running turn goes on without this CLI.
///
/// # Errors
///
/// When the core refuses the request, closes the pipe before the turn
/// ends, or ends the turn `failed` or `interrupted`; or when `out` cannot
/// be written.
pub async fn ask<S, O>(session: &mut Session<S>, text: &str, out: &mut O) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
    O: Write + Send,
{
    let outcome = session.request(Command::typed(text.to_owned())).await?;
    let turn_id = match outcome {
        CommandOutcome::TurnStarted { turn_id } => turn_id,
        // A typed « oui » or « non » that answers an open card is accepted
        // by the running turn, not started as a turn of its own (the
        // command's doc); there is no answer for this CLI to print.
        CommandOutcome::Accepted => {
            out.write_all(b"accepted\n")
                .context("the answer cannot be written")?;
            out.flush().context("the answer cannot be written")?;
            return Ok(());
        }
        CommandOutcome::Rejected { error } => return Err(error.into()),
        CommandOutcome::Status { .. }
        | CommandOutcome::ToolAnswered { .. }
        | CommandOutcome::Profiles { .. }
        | CommandOutcome::ProfileAdded { .. }
        | CommandOutcome::Plugins { .. }
        | CommandOutcome::Memory { .. }
        | CommandOutcome::Sessions { .. }
        | CommandOutcome::Session { .. }
        | CommandOutcome::Settings { .. }
        | CommandOutcome::AudioDevices { .. }
        | CommandOutcome::Voices { .. }
        | CommandOutcome::Onboarding { .. }
        | CommandOutcome::ModelsFolder { .. }
        | CommandOutcome::Connections { .. }
        | CommandOutcome::ConnectionCatalogue { .. }
        | CommandOutcome::Connection { .. }
        | CommandOutcome::ConnectionMetadata { .. }
        | CommandOutcome::ConnectionSearch { .. }
        | CommandOutcome::Accounts { .. }
        | CommandOutcome::PluginSettings { .. }
        | CommandOutcome::PermissionSettings { .. }
        | CommandOutcome::Shortcuts { .. }
        | CommandOutcome::Autostart { .. }
        | CommandOutcome::Screens { .. } => {
            bail!("the core answered turn.submit with another command's answer")
        }
    };

    let (status, error) = loop {
        let Some(envelope) = session.next_event().await? else {
            bail!("Jarvis closed the pipe before the turn ended");
        };
        // Another request — the core interrupts this turn — carries its
        // own events; only this turn's answer is printed.
        if envelope.turn_id.as_ref() != Some(&turn_id) {
            continue;
        }
        match envelope.event {
            Event::TurnDelta { text } => {
                out.write_all(printable(&text).as_bytes())
                    .context("the answer cannot be written")?;
                out.flush().context("the answer cannot be written")?;
            }
            Event::TurnEnded { status, error, .. } => break (status, error),
            _ => {}
        }
    };

    out.write_all(b"\n")
        .context("the answer cannot be written")?;
    out.flush().context("the answer cannot be written")?;
    match (status, error) {
        (TurnStatus::Done, _) => Ok(()),
        (TurnStatus::Failed, Some(error)) => bail!("the turn failed: {error}"),
        (TurnStatus::Failed, None) => bail!("the turn failed"),
        (TurnStatus::Interrupted, _) => bail!("the turn was interrupted"),
        (TurnStatus::Running | TurnStatus::WaitingPermission, _) => {
            bail!("the core ended the turn while it was still running")
        }
    }
}

/// Stops listening and keeps the conversation (EF-26).
///
/// # Errors
///
/// When the core refuses `listen.pause`, closes the pipe, or answers
/// another command.
pub async fn pause<S>(session: &mut Session<S>) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    accepted(session, Command::ListenPause).await
}

/// Stops listening and closes the conversation (EF-27).
///
/// # Errors
///
/// When the core refuses `listen.stop`, closes the pipe, or answers
/// another command.
pub async fn stop<S>(session: &mut Session<S>) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    accepted(session, Command::ListenStop).await
}

async fn accepted<S>(session: &mut Session<S>, command: Command) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    match session.request(command).await? {
        CommandOutcome::Accepted => Ok(()),
        CommandOutcome::Rejected { error } => Err(error.into()),
        CommandOutcome::Status { .. }
        | CommandOutcome::TurnStarted { .. }
        | CommandOutcome::ToolAnswered { .. }
        | CommandOutcome::Profiles { .. }
        | CommandOutcome::ProfileAdded { .. }
        | CommandOutcome::Plugins { .. }
        | CommandOutcome::Memory { .. }
        | CommandOutcome::Sessions { .. }
        | CommandOutcome::Session { .. }
        | CommandOutcome::Settings { .. }
        | CommandOutcome::AudioDevices { .. }
        | CommandOutcome::Voices { .. }
        | CommandOutcome::Onboarding { .. }
        | CommandOutcome::ModelsFolder { .. }
        | CommandOutcome::Connections { .. }
        | CommandOutcome::ConnectionCatalogue { .. }
        | CommandOutcome::Connection { .. }
        | CommandOutcome::ConnectionMetadata { .. }
        | CommandOutcome::ConnectionSearch { .. }
        | CommandOutcome::Accounts { .. }
        | CommandOutcome::PluginSettings { .. }
        | CommandOutcome::PermissionSettings { .. }
        | CommandOutcome::Shortcuts { .. }
        | CommandOutcome::Autostart { .. }
        | CommandOutcome::Screens { .. } => {
            bail!("the core answered the command with another command's answer")
        }
    }
}

/// `text` without the control characters a terminal obeys: the answer is the
/// model's, which may repeat what it read outside, an escape sequence that
/// rewrites the screen or the clipboard included. Lines and tabs stay.
fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// The state in the CLI's lines: one `key: value` per line, the same keys
/// whatever the state.
fn render(core: &CoreStatus) -> String {
    format!(
        "listening: {}\nmodel: {}\nprofile: {}\nvoice: {}\nvoice output: {}\nspeaking: {}\nsession: {}\nturn: {}\ncards: {}\nnotices: {}\n",
        core.listen.as_str(),
        model(&core.model),
        core.profile,
        voice(core.voice.as_ref()),
        on_off(core.voice_output),
        yes_no(core.speaking),
        or_none(core.session_id.as_ref()),
        or_none(core.active_turn.as_ref()),
        core.pending_requests.len(),
        core.notices.len(),
    )
}

fn model(health: &ModelHealth) -> String {
    match health {
        ModelHealth::Stopped
        | ModelHealth::Downloading { .. }
        | ModelHealth::Starting
        | ModelHealth::Ready => health.kind().to_owned(),
        ModelHealth::Degraded { reason } => format!("degraded: {reason}"),
        ModelHealth::Down { reason } => format!("down: {reason}"),
    }
}

fn voice(health: Option<&VoiceHealth>) -> String {
    match health {
        None => "not reported".to_owned(),
        Some(VoiceHealth::Ready) => "ready".to_owned(),
        Some(VoiceHealth::NoDevice) => "no device".to_owned(),
        Some(VoiceHealth::Failed { reason }) => format!("failed: {reason}"),
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn or_none<T: std::fmt::Display>(value: Option<&T>) -> String {
    value.map_or_else(|| "none".to_owned(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::{ModelHealth, model, printable};

    #[test]
    fn nothing_a_terminal_obeys_is_printed() {
        assert_eq!(
            printable("a\u{1b}]52;c;x\u{7}\r\n\tb\u{9b}"),
            "a]52;c;x\n\tb"
        );
    }

    #[test]
    fn a_model_health_keeps_its_kind_and_its_reason() {
        assert_eq!(model(&ModelHealth::Ready), "ready");
        assert_eq!(
            model(&ModelHealth::Degraded {
                reason: "slow".to_owned(),
            }),
            "degraded: slow"
        );
        assert_eq!(
            model(&ModelHealth::Down {
                reason: "crash".to_owned(),
            }),
            "down: crash"
        );
    }
}

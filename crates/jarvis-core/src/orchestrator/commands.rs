//! The HUD's, the CLI's and the shortcuts' commands about turns, speech,
//! profiles and listening (spec §6.7): `turn.submit`, `turn.interrupt`,
//! `speech.stop`, `voice.output`, `profile.list`, `profile.select`,
//! `listen.wake`, `listen.pause`, `listen.stop`.

use jarvis_protocol::{Command, CommandError, CommandOutcome, ListenState, ModelHealth, UserInput};

use super::Orchestrator;

impl Orchestrator {
    /// Handles `command` if it is one of the orchestrator's; otherwise
    /// gives it back, for the service that owns it (as
    /// [`Arc::try_unwrap`](std::sync::Arc::try_unwrap) gives its value
    /// back).
    ///
    /// A refusal is an outcome: [`CommandOutcome::Rejected`].
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the orchestrator's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let outcome = match command {
            // Typed text only: the core alone builds the other sources.
            Command::TurnSubmit { text } => match self.model_ready() {
                Ok(()) => CommandOutcome::TurnStarted {
                    turn_id: self.submit(UserInput::Text { text }).await,
                },
                Err(error) => CommandOutcome::Rejected { error },
            },
            Command::TurnInterrupt { turn_id } => accepted(self.interrupt(&turn_id).await),
            Command::SpeechStop => {
                self.stop_speech().await;
                CommandOutcome::Accepted
            }
            Command::VoiceOutput { enabled } => {
                self.set_voice_output(enabled).await;
                CommandOutcome::Accepted
            }
            Command::ProfileList => CommandOutcome::Profiles {
                profiles: self.profiles.all(),
                active: self.profiles.active().name,
            },
            Command::ProfileSelect { profile } => {
                // Checked first: a mistyped name never cuts the answer in
                // progress. A real switch ends the running turn, as any new
                // request does.
                if self
                    .profiles
                    .all()
                    .iter()
                    .any(|known| known.name == profile)
                {
                    self.interrupt_current().await;
                    accepted(self.profiles.select(&profile).await)
                } else {
                    CommandOutcome::Rejected {
                        error: CommandError::UnknownProfile { profile },
                    }
                }
            }
            // Passed on to the voice as they come (JAR-108). The listening
            // state machine (JAR-106) will stand between: it keeps or ends
            // the session and publishes `listen.state`.
            Command::ListenWake => self.set_listen_state(ListenState::Active).await,
            Command::ListenPause => self.set_listen_state(ListenState::Paused).await,
            Command::ListenStop => self.set_listen_state(ListenState::Idle).await,
            other => return Err(other),
        };
        Ok(outcome)
    }

    async fn set_listen_state(&self, state: ListenState) -> CommandOutcome {
        self.voice.set_listen_state(state).await;
        CommandOutcome::Accepted
    }

    /// Refuses a request while the model cannot answer it: it would only
    /// fail. Before any state is known, the request goes ahead.
    fn model_ready(&self) -> Result<(), CommandError> {
        match self.shared.lock().model {
            Some(
                ModelHealth::Stopped
                | ModelHealth::Downloading { .. }
                | ModelHealth::Starting
                | ModelHealth::Down { .. },
            ) => Err(CommandError::ModelUnavailable),
            Some(ModelHealth::Ready | ModelHealth::Degraded { .. }) | None => Ok(()),
        }
    }
}

fn accepted(result: Result<(), CommandError>) -> CommandOutcome {
    match result {
        Ok(()) => CommandOutcome::Accepted,
        Err(error) => CommandOutcome::Rejected { error },
    }
}

//! The HUD's, the CLI's and the shortcuts' commands about turns, speech,
//! profiles, listening, the history and the settings (spec §6.7):
//! `turn.submit`, `turn.interrupt`, `speech.stop`, `conversation.suspend`,
//! `voice.output`, `voice.mute`, `voice.ptt`, `profile.list`,
//! `profile.select`, `listen.wake`, `listen.pause`, `listen.stop`,
//! `history.list`, `history.get`, `history.resume`, `history.delete`,
//! `memory.list`, `memory.update`, `memory.forget`, `memory.clear`,
//! `settings.get`, `settings.update`, `audio.devices`, `voice.list`,
//! `voice.test`, `theme.select`, `hud.show`, `tool.run`.

use std::sync::Arc;

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, ModelHealth, ModelProfileId, RequestedAction,
    TurnId, UserInput,
};

use super::Orchestrator;
use crate::models_move::ModelsMoveGate;

impl Orchestrator {
    /// Gives the orchestrator the gate a models folder move holds: a
    /// recognition change and a profile choice during the move are refused
    /// (ADR-0128). Set once, at assembly.
    pub fn guard_moves(&self, gate: Arc<ModelsMoveGate>) {
        if self.move_gate.set(gate).is_err() {
            tracing::warn!("the orchestrator already has a move gate");
        }
    }

    /// Whether a models folder move holds the orchestrator now.
    pub(super) fn moving(&self) -> bool {
        self.move_gate.get().is_some_and(|gate| gate.moving())
    }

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
            // Typed text only: the core alone builds the other sources. A
            // pause, or a « oui » or « non » while a turn runs, is handled
            // first, with or without a model.
            Command::TurnSubmit { text } => match self.typed_answer(&text).await {
                Some(outcome) => outcome,
                None => match self.model_ready() {
                    Ok(()) => started(self.submit(UserInput::Text { text }).await),
                    Err(error) => CommandOutcome::Rejected { error },
                },
            },
            Command::TurnInterrupt { turn_id } => accepted(self.interrupt(&turn_id).await),
            Command::SpeechStop => {
                self.stop_speech().await;
                CommandOutcome::Accepted
            }
            Command::ConversationSuspend => {
                self.suspend().await;
                CommandOutcome::Accepted
            }
            Command::VoiceOutput { enabled } => {
                self.set_voice_output(enabled).await;
                CommandOutcome::Accepted
            }
            Command::VoiceMute { muted } => self.mute(muted).await,
            // The push-to-talk key: held, it opens the
            // conversation without the wake word; released, the voice ends
            // the utterance where the audio stops.
            Command::VoicePtt { pressed } => self.push_to_talk(pressed).await,
            Command::ProfileList => CommandOutcome::Profiles {
                profiles: self.profiles.all(),
                active: self.profiles.active().name,
            },
            Command::ProfileSelect { profile } => self.select_profile(profile).await,
            // A GGUF file the user brought: checked and recorded,
            // not chosen; `profile.select` chooses it. Adding one ends no
            // turn: the model in use does not change.
            Command::ProfileAdd { path } => match self.profiles.add(&path).await {
                Ok(added) => CommandOutcome::ProfileAdded {
                    profiles: self.profiles.all(),
                    active: self.profiles.active().name,
                    exceeds_card: added.exceeds_card,
                },
                Err(error) => CommandOutcome::Rejected { error },
            },
            // The shortcuts' and the HUD's: a pause keeps the
            // session, which the next wake resumes (EF-26); a stop closes it
            // (EF-27).
            Command::ListenWake => {
                self.close_request();
                self.wake_by_shortcut().await
            }
            Command::ListenPause => {
                self.forget_awaited();
                self.listen.pause().await;
                CommandOutcome::Accepted
            }
            Command::ListenStop => {
                self.end_conversation().await;
                CommandOutcome::Accepted
            }
            Command::HistoryList {
                query,
                after,
                limit,
            } => self.history_list(query, after, limit).await,
            Command::HistoryGet { session_id } => self.history_get(session_id).await,
            // The memory (EF-29): listed, corrected and erased whether it
            // is on or off.
            Command::MemoryList { after, limit } => self.memory.list(after, limit).await,
            Command::MemoryUpdate { id, content } => {
                let lang = self.shared.lock().config.settings.language;
                self.memory.update(id, content, lang).await
            }
            Command::MemoryForget { id } => self.memory.forget(id).await,
            Command::MemoryClear => self.memory.clear().await,
            Command::SettingsGet => CommandOutcome::Settings {
                settings: self.settings(),
            },
            Command::SettingsUpdate { settings } => self.update_settings(*settings).await,
            // The voice's microphones: an empty list while the
            // voice has not started, or cannot list them.
            Command::AudioDevices => CommandOutcome::AudioDevices {
                devices: self.voice.input_devices().await,
            },
            Command::VoiceList => self.list_voices().await,
            Command::VoiceTest { lang } => self.test_voice(lang).await,
            Command::ThemeSelect { theme } => accepted(self.select_theme(theme).await),
            Command::HistoryResume { session_id } => self.history_resume(session_id).await,
            Command::HistoryDelete { session_id } => self.history_delete(session_id).await,
            // A view asked by the user outside the HUD (the tray icon's
            // menu) reaches the HUD as the spoken « plein écran »
            // does: one `ui.show`, which the HUD follows.
            Command::HudShow { screen, page } => match screen.view(page) {
                Some(view) => {
                    self.bus.publish(None, Event::UiShow { view });
                    CommandOutcome::Accepted
                }
                None => CommandOutcome::Rejected {
                    error: CommandError::InvalidArgument {
                        reason: "a page is for the settings only".into(),
                    },
                },
            },
            Command::ToolRun {
                plugin_id,
                tool,
                arguments,
                label,
            } => self.run_action(plugin_id, tool, arguments, label).await,
            other => return Err(other),
        };
        Ok(outcome)
    }

    /// `profile.select`. Checked first: a mistyped name never cuts the answer
    /// in progress. A real switch ends the running turn, as any new request
    /// does.
    async fn select_profile(&self, profile: ModelProfileId) -> CommandOutcome {
        if self.moving() {
            CommandOutcome::Rejected {
                error: crate::models_move::moving_error(),
            }
        } else if self.has_profile(&profile) {
            // Held until the switch is accepted: no install starts in
            // between.
            match self.interrupt_for_change().await {
                Ok(_running) => accepted(self.profiles.select(&profile).await),
                Err(error) => CommandOutcome::Rejected { error },
            }
        } else {
            CommandOutcome::Rejected {
                error: CommandError::UnknownProfile { profile },
            }
        }
    }

    /// `tool.run`: a read the gate lets run unseen runs at once and its
    /// result is the answer; any other call is a turn that runs it,
    /// reviewed by the gate and announced like any other. Neither asks the
    /// model, so both run whatever the model's health. The engine refuses a
    /// tool that is not the plugin's own, or whose plugin does not run.
    async fn run_action(
        &self,
        plugin_id: jarvis_protocol::PluginId,
        tool: String,
        arguments: serde_json::Value,
        label: String,
    ) -> CommandOutcome {
        if !arguments.is_object() {
            return CommandOutcome::Rejected {
                error: CommandError::InvalidArgument {
                    reason: "the arguments are not an object".to_owned(),
                },
            };
        }
        let action = RequestedAction {
            plugin_id,
            tool,
            arguments,
        };
        let lang = self.shared.lock().config.settings.language;
        if let Some(result) = self.engine.run_unseen(&action, lang).await {
            return CommandOutcome::ToolAnswered { result };
        }
        let input = UserInput::Action {
            plugin_id: action.plugin_id.clone(),
            text: label,
        };
        started(self.start_with(input, None, None, Some(action)).await)
    }

    /// Whether `config.toml` has the profile `name`.
    pub(super) fn has_profile(&self, name: &ModelProfileId) -> bool {
        self.profiles.all().iter().any(|known| &known.name == name)
    }

    /// Refuses a request while the model cannot answer it: it would only
    /// fail. Before any state is known, the request goes ahead.
    pub(super) fn model_ready(&self) -> Result<(), CommandError> {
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

fn started(result: Result<TurnId, CommandError>) -> CommandOutcome {
    match result {
        Ok(turn_id) => CommandOutcome::TurnStarted { turn_id },
        Err(error) => CommandOutcome::Rejected { error },
    }
}

fn accepted(result: Result<(), CommandError>) -> CommandOutcome {
    match result {
        Ok(()) => CommandOutcome::Accepted,
        Err(error) => CommandOutcome::Rejected { error },
    }
}

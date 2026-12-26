//! The microphone's mode (`voice.mute`, `pushToTalk`) and the push-to-talk key
//! (`voice.ptt`). The mode is read from two facts: the user cut the
//! microphone, for as long as Jarvis runs, and `pushToTalk`, a setting. So
//! opening it again finds the mode it had, and the settings screen and the
//! HUD's button never disagree (ADR-0124).

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, Lang, NoticeLevel, VoiceMode, WakeSource,
};

use super::Orchestrator;
use crate::events::Delivery;

impl Orchestrator {
    /// The microphone's mode: cut, or as `pushToTalk` says.
    #[must_use]
    pub fn voice_mode(&self) -> VoiceMode {
        let shared = self.shared.lock();
        mode_of(shared.muted, shared.config.settings.push_to_talk)
    }

    /// `voice.mute`: cuts the microphone, or opens it again in the mode
    /// `pushToTalk` says. A mode the voice refuses changes nothing.
    ///
    /// Cut, the microphone is closed: neither the name nor a barge-in is
    /// heard, and the key is let go. The turn that runs goes on, and typing
    /// works.
    pub(super) async fn mute(&self, muted: bool) -> CommandOutcome {
        let mut published = self.microphone.lock().await;
        // `pushToTalk` changes under the same lock.
        let mode = mode_of(muted, self.settings().push_to_talk);
        if let Err(error) = self.tell_voice(mode).await {
            return CommandOutcome::Rejected { error };
        }
        self.shared.lock().muted = muted;
        self.publish_mode(&mut published, mode).await;
        CommandOutcome::Accepted
    }

    /// Applies `change`, which sets `pushToTalk` to `push_to_talk`, once
    /// the voice took the mode it gives: the setting and the voice never
    /// disagree. A cut microphone stays cut.
    ///
    /// # Errors
    ///
    /// The voice's refusal, `change` not called; or `change`'s own, the
    /// voice put back in the mode in force.
    pub(super) async fn change_push_to_talk<T>(
        &self,
        push_to_talk: bool,
        change: impl FnOnce() -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        let mut published = self.microphone.lock().await;
        let muted = self.shared.lock().muted;
        self.tell_voice(mode_of(muted, push_to_talk)).await?;
        let changed = change();
        let mode = self.voice_mode();
        if changed.is_ok() {
            self.publish_mode(&mut published, mode).await;
        } else if let Err(error) = self.tell_voice(mode).await {
            tracing::warn!(%error, ?mode, "the voice did not take back the microphone's mode");
        }
        changed
    }

    /// Puts the microphone in the mode in force, at start, before the voice
    /// opens it.
    pub async fn follow_microphone(&self) {
        let mut published = self.microphone.lock().await;
        let mode = self.voice_mode();
        if let Err(error) = self.tell_voice(mode).await {
            tracing::warn!(%error, ?mode, "the voice did not take the microphone's mode");
            return;
        }
        self.publish_mode(&mut published, mode).await;
    }

    /// The push-to-talk key (`voice.ptt`): the microphone runs in
    /// `Ptt` mode while it is held, so the voice hears a request without
    /// the wake word and ends the utterance where the audio stops when it
    /// is released (`voice.final`). The press opens the listening window
    /// that hears that final; the release puts the microphone back in the
    /// mode in force. A press is refused while the microphone is cut.
    ///
    /// The key's two commands are applied one at a time: a quick tap sends
    /// the release while the press is still telling the voice, and the
    /// other order would leave the key held.
    pub(super) async fn push_to_talk(&self, pressed: bool) -> CommandOutcome {
        let _key = self.microphone.lock().await;
        let mode = self.voice_mode();
        if pressed {
            if mode == VoiceMode::Muted {
                return CommandOutcome::Rejected {
                    error: CommandError::MicrophoneClosed { mode },
                };
            }
            if let Err(error) = self.tell_voice(VoiceMode::Ptt).await {
                return CommandOutcome::Rejected { error };
            }
            self.close_request();
            // The window is what lets the transcript through, for as long
            // as the key is held.
            let press = self.listen.press_key().await;
            self.voice.push_to_talk(true, press).await;
        } else {
            // Before the voice hears of it: its `voice.released` closes the
            // window of a key let go only.
            let press = self.listen.release_key().await;
            // Then the voice ends the utterance at once, and the microphone
            // takes its mode back.
            self.voice.push_to_talk(false, press).await;
            if let Err(error) = self.tell_voice(mode).await {
                return CommandOutcome::Rejected { error };
            }
        }
        CommandOutcome::Accepted
    }

    /// `listen.wake`: opens the listening, unless the microphone does not
    /// listen by itself: nobody would be heard in that window. While Jarvis
    /// speaks, silences him first and interrupts the running turn unless a
    /// validation card waits for an answer, where only the voice stops.
    pub(super) async fn wake_by_shortcut(&self) -> CommandOutcome {
        // Checked before cutting: a closed microphone refuses without
        // silencing an answer.
        if let mode @ (VoiceMode::Muted | VoiceMode::Ptt) = self.voice_mode() {
            return CommandOutcome::Rejected {
                error: CommandError::MicrophoneClosed { mode },
            };
        }
        // Cut before taking `microphone`: a turn that changes `pushToTalk`
        // waits for that lock and would deadlock against `interrupt_current`.
        if self.listen.cut_speech() {
            // The voice first, before any wait (ADR-0127).
            self.stop_speech().await;
            if self.cards.pending().is_empty() {
                self.interrupt_current().await;
            }
        }
        // Held to the end: a cut meanwhile must find the window to close.
        let _microphone = self.microphone.lock().await;
        match self.voice_mode() {
            VoiceMode::Listen => {
                self.listen.wake(WakeSource::Shortcut).await;
                CommandOutcome::Accepted
            }
            mode @ (VoiceMode::Muted | VoiceMode::Ptt) => CommandOutcome::Rejected {
                error: CommandError::MicrophoneClosed { mode },
            },
        }
    }

    /// Handles `command` from where its refusal shows nowhere (a global
    /// shortcut, the tray): a wake the closed microphone refuses is
    /// explained by a notice.
    ///
    /// # Errors
    ///
    /// As [`try_handle`](Self::try_handle).
    pub async fn try_handle_unseen(&self, command: Command) -> Result<CommandOutcome, Command> {
        let outcome = self.try_handle(command).await?;
        if let CommandOutcome::Rejected {
            error: CommandError::MicrophoneClosed { mode },
        } = &outcome
        {
            let text = microphone_closed(self.settings().language, *mode);
            self.bus
                .notify(NoticeLevel::Info, text.to_owned(), Delivery::Shown);
        }
        Ok(outcome)
    }

    /// Tells the listening and the clients that the voice took `mode`,
    /// when it is not the one `published`.
    async fn publish_mode(&self, published: &mut VoiceMode, mode: VoiceMode) {
        if *published == mode {
            return;
        }
        if mode == VoiceMode::Muted {
            // Cut while the key was held: its release may never come.
            let press = self.listen.release_key().await;
            self.voice.push_to_talk(false, press).await;
        }
        self.listen.set_hands_free(mode == VoiceMode::Listen).await;
        *published = mode;
        self.bus.publish(None, Event::VoiceMode { mode });
    }

    async fn tell_voice(&self, mode: VoiceMode) -> Result<(), CommandError> {
        self.voice
            .set_mode(mode)
            .await
            .map_err(|error| CommandError::VoiceUnavailable {
                reason: error.to_string(),
            })
    }
}

/// The mode the two facts give.
fn mode_of(muted: bool, push_to_talk: bool) -> VoiceMode {
    if muted {
        VoiceMode::Muted
    } else if push_to_talk {
        VoiceMode::Ptt
    } else {
        VoiceMode::Listen
    }
}

/// Why Jarvis does not listen, and how to speak to him.
fn microphone_closed(lang: Lang, mode: VoiceMode) -> &'static str {
    match (lang, mode) {
        (Lang::Fr, VoiceMode::Ptt) => {
            "« Appuyer pour parler » est activé : maintiens Espace dans ma fenêtre pour me parler."
        }
        (Lang::Fr, _) => "Mon micro est coupé : rétablis-le sur l'écran principal.",
        (Lang::En, VoiceMode::Ptt) => "Push to talk is on: hold Space in my window to speak to me.",
        (Lang::En, _) => "My microphone is off: turn it back on from the main screen.",
    }
}

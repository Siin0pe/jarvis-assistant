//! The microphone's mode (`voice.set_mode`) and the push-to-talk key
//! (`voice.ptt`). The mode is read from two facts: the user cut the
//! microphone, for as long as Jarvis runs, and `pushToTalk`, a setting. So
//! opening it again finds the mode it had, and the settings screen and the
//! HUD's button never disagree (ADR-0124).

use std::convert::Infallible;

use jarvis_protocol::{CommandError, CommandOutcome, Event, VoiceMode, WakeSource};

use super::Orchestrator;

impl Orchestrator {
    /// The microphone's mode: cut, or as `pushToTalk` says.
    #[must_use]
    pub fn voice_mode(&self) -> VoiceMode {
        let shared = self.shared.lock();
        if shared.muted {
            VoiceMode::Muted
        } else if shared.config.settings.push_to_talk {
            VoiceMode::Ptt
        } else {
            VoiceMode::Listen
        }
    }

    /// `voice.set_mode`: cuts the microphone, or opens it in the mode
    /// asked, which the settings then keep. A mode the voice refuses
    /// changes nothing.
    ///
    /// Cut, the microphone is closed: neither the name nor a barge-in is
    /// heard, and the key is let go. The turn that runs goes on, and typing
    /// works.
    pub(super) async fn set_microphone(&self, mode: VoiceMode) -> CommandOutcome {
        let recorded = {
            let mut published = self.microphone.lock().await;
            if let Err(error) = self.tell_voice(mode).await {
                return CommandOutcome::Rejected { error };
            }
            self.shared.lock().muted = mode == VoiceMode::Muted;
            let push_to_talk = match mode {
                VoiceMode::Muted => None,
                VoiceMode::Listen => Some(false),
                VoiceMode::Ptt => Some(true),
            };
            let Ok(changed) = self.change_settings(|in_use| {
                let wanted = push_to_talk.unwrap_or(in_use.push_to_talk);
                let changed = in_use.push_to_talk != wanted;
                in_use.push_to_talk = wanted;
                Ok::<_, Infallible>(changed)
            });
            self.publish_mode(&mut published, mode).await;
            changed.is_some()
        };
        if recorded {
            self.record_settings().await;
        }
        CommandOutcome::Accepted
    }

    /// Puts the microphone in the mode in force: at start, before the voice
    /// opens it, and after a change of `pushToTalk`.
    pub async fn follow_microphone(&self) {
        let mut published = self.microphone.lock().await;
        // Read under the lock: of two changes, the last one stands.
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
            // The window is what lets the transcript through: the voice
            // finishes the utterance on the release and sends it after.
            self.listen.wake(WakeSource::Shortcut).await;
            self.voice.push_to_talk(true).await;
        } else {
            // First, so the voice ends the utterance at once; then the
            // microphone takes its mode back.
            self.voice.push_to_talk(false).await;
            if let Err(error) = self.tell_voice(mode).await {
                return CommandOutcome::Rejected { error };
            }
        }
        CommandOutcome::Accepted
    }

    /// `listen.wake`: opens the listening, unless the microphone does not
    /// listen by itself: nobody would be heard in that window.
    pub(super) async fn wake_by_shortcut(&self) -> CommandOutcome {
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

    /// Tells the listening and the clients that the voice took `mode`,
    /// when it is not the one `published`.
    async fn publish_mode(&self, published: &mut VoiceMode, mode: VoiceMode) {
        if *published == mode {
            return;
        }
        if mode == VoiceMode::Muted {
            // Cut while the key was held: its release may never come.
            self.voice.push_to_talk(false).await;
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

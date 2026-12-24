//! The voice's events and direct commands (spec §6.1, §6.2): the wake word
//! wakes Jarvis, the push-to-talk key opens the conversation without it
//! (`voice.ptt`), a spoken request starts a turn or runs a direct
//! command (`direct.rs`), a barge-in ends the turn unless it waits on a
//! card, and the speech state
//! and the first word heard (ENF-01, published as `turn.first_word`) come
//! from `tts.started` / `tts.ended`, and the sentence the voice reads
//! (`speech.sentence`) from `tts.sentence`.
//!
//! Out of a conversation that listens, only the wake word counts (EF-25): a
//! transcript is then another voice in the room, dropped. Awake, Jarvis
//! listens without the wake word only inside a window, after a wake or after
//! he spoke; « merci » closes it. In the window an answer opened, a flow of
//! speech longer than any reply (a video, a television) is ignored. A barge-in still cuts an
//! answer being spoken, whatever the state (EF-05, §6.1), and awake,
//! « stop » cuts the running turn outside a window too: a turn that thinks
//! past the window still stops. The same task closes the conversation when its end comes
//! without an exchange.

use std::sync::{Arc, Weak};

use jarvis_protocol::{
    CommandError, CommandOutcome, Event, ListenState, VoiceEvent, VoiceMode, WakeSource,
};
use tokio::task::JoinHandle;

use super::Orchestrator;
use super::voice_replies::is_test_speech;
use crate::DirectCommand;
use crate::listen::{Cue, Exchange, FollowUp, Said};

impl Orchestrator {
    /// Starts listening to the voice's events, and to the end of a
    /// conversation without an exchange, which closes its session as
    /// `listen.stop` does. `None` when the events were taken already: one
    /// listener only.
    ///
    /// The task holds the orchestrator weakly (Rust Book, ch. 15.6): it
    /// never keeps it alive, and ends once it is dropped or the voice's
    /// channel closes. Both waits are cancel safe: `recv` loses no event,
    /// and an end not yet seen stays for the next `session_ended`.
    pub fn listen(self: &Arc<Self>) -> Option<JoinHandle<()>> {
        let mut events = self.voice.take_events()?;
        let orchestrator = Arc::downgrade(self);
        let listen = Arc::clone(&self.listen);
        Some(tokio::spawn(async move {
            loop {
                let event = tokio::select! {
                    event = events.recv() => event,
                    () = listen.session_ended() => {
                        let Some(orchestrator) = Weak::upgrade(&orchestrator) else {
                            return;
                        };
                        orchestrator.end_session_at_rest().await;
                        continue;
                    }
                };
                let Some(event) = event else { return };
                let Some(orchestrator) = Weak::upgrade(&orchestrator) else {
                    return;
                };
                orchestrator.on_voice(event).await;
            }
        }))
    }

    async fn on_voice(&self, event: VoiceEvent) {
        match event {
            VoiceEvent::Wake => {
                self.listen.wake(WakeSource::WakeWord).await;
            }
            VoiceEvent::Final {
                text,
                lang,
                speech_end_ms,
            } => {
                if self.listen.hears_final(self.said(&text).await).await {
                    self.on_said(text, lang, speech_end_ms).await;
                } else if self.stops_outside_window(&text).await {
                    tracing::debug!("stop outside a listening window");
                    self.interrupt_said(speech_end_ms).await;
                } else {
                    // Never the transcript: it is what the user said (ENF-10).
                    tracing::info!(state = ?self.listen.state(), "not a request, voice ignored");
                }
                // A request that closed the window and started nothing
                // leaves nothing to end the listening.
                self.listen.settle().await;
            }
            VoiceEvent::BargeIn => {
                self.listen.on_barge_in().await;
                self.cut_by_the_user().await;
            }
            // A voice test is no answer: neither its start nor its
            // end touch the listening timers. Its id says so, so no list has
            // to remember it.
            VoiceEvent::TtsStarted { turn_id } if is_test_speech(&turn_id) => {
                self.bus
                    .publish(None, Event::SpeechState { speaking: true });
            }
            VoiceEvent::TtsEnded { turn_id } if is_test_speech(&turn_id) => {
                self.bus
                    .publish(None, Event::SpeechState { speaking: false });
            }
            VoiceEvent::TtsStarted { turn_id } => {
                let (speaker, first_word) = {
                    let mut shared = self.shared.lock();
                    let speaker = shared.said.speaker_of(&turn_id);
                    let first_word = shared.first_word(&speaker);
                    (speaker, first_word)
                };
                if let Some(after_ms) = first_word {
                    self.bus
                        .publish(Some(speaker), Event::TurnFirstWord { after_ms });
                }
                self.listen.on_tts_started().await;
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: true });
            }
            VoiceEvent::TtsSentence { turn_id, .. } if is_test_speech(&turn_id) => {}
            // Where the sentence ends in the answer: the HUD shows the answer
            // as far as the voice reads it.
            VoiceEvent::TtsSentence { turn_id, index } => {
                let end = self.shared.lock().said.said_end(&turn_id, index);
                if let Some(end) = end {
                    self.bus
                        .publish(Some(turn_id), Event::SpeechSentence { end: Some(end) });
                }
            }
            VoiceEvent::TtsEnded { turn_id } => {
                // An answer is an exchange: the automatic pause counts from
                // its end, and Jarvis listens without the wake word for a
                // while.
                // While a card waits, any speech that ends leaves the window
                // its answer comes in.
                let question = self.shared.lock().said.question_ended(&turn_id);
                if self.open_card().await.is_some() {
                    self.listen.on_question().await;
                } else if question && self.running_turn().await.is_some() {
                    self.listen.on_question_outlived().await;
                } else {
                    self.listen.on_answer_spoken().await;
                }
                self.bus
                    .publish(Some(turn_id), Event::SpeechState { speaking: false });
            }
            VoiceEvent::Health { health } => {
                self.bus.publish(None, Event::VoiceHealth { health });
            }
            VoiceEvent::SpeechStart => self.listen.on_speech_start().await,
        }
    }

    /// The user speaks over Jarvis (`voice.bargein`): the turn ends, unless
    /// it waits on a card. There the words may be its answer, so only the
    /// voice stops, and their transcript decides: « oui » and « non » answer
    /// the card, « stop » ends the turn, another request takes its place.
    async fn cut_by_the_user(&self) {
        if self.open_card().await.is_none() {
            self.interrupt_current().await;
            return;
        }
        self.shared.lock().said.question_unheard();
        self.voice.stop().await;
        // Ahead of the `tts.ended` of what was cut: the transcript may
        // come first.
        self.listen.on_question().await;
    }

    /// What `text` is if a window an answer opened hears it: a direct
    /// command always answers (« merci », « stop », « oui »), and so does a
    /// refusal of the open card (« annule »); anything else
    /// is read against the conversation's last exchange.
    async fn said(&self, text: &str) -> Said {
        if DirectCommand::recognize(text).is_some() || self.refusal(text).await.is_some() {
            return Said::as_read(text, FollowUp::Answers(Cue::Command));
        }
        let last = self.shared.lock().session.last_answer();
        let exchange = last.as_deref().map(|turn| Exchange {
            request: turn.input.text(),
            answer: &turn.output,
        });
        Said::read(text, exchange)
    }

    /// Whether `text`, heard awake outside a listening window, is
    /// « stop » to the turn that runs. In a pause, or with no turn, it is
    /// another voice (EF-25).
    async fn stops_outside_window(&self, text: &str) -> bool {
        self.listen.state() == ListenState::Active
            && DirectCommand::recognize(text) == Some(DirectCommand::Interrupt)
            && self.running_turn().await.is_some()
    }

    /// The push-to-talk key (`voice.ptt`): the microphone runs in
    /// `Ptt` mode while it is held, so the voice hears a request without
    /// the wake word and ends the utterance where the audio stops when it
    /// is released (`voice.final`). The press opens the listening window
    /// that hears that final; the release puts the microphone back in
    /// `Listen`, the mode Jarvis runs in otherwise.
    ///
    /// The key's two commands are applied one at a time: a quick tap sends
    /// the release while the press is still telling the voice, and the
    /// other order would leave the key held.
    pub(super) async fn push_to_talk(&self, pressed: bool) -> CommandOutcome {
        let _key = self.ptt.lock().await;
        if pressed {
            if let Err(error) = self.set_voice_mode(VoiceMode::Ptt).await {
                return CommandOutcome::Rejected { error };
            }
            // The window is what lets the transcript through: the voice
            // finishes the utterance on the release and sends it after.
            self.listen.wake(WakeSource::Shortcut).await;
            self.voice.push_to_talk(true).await;
        } else {
            // First, so the voice ends the utterance at once; then the
            // microphone listens for « Jarvis » again.
            self.voice.push_to_talk(false).await;
            if let Err(error) = self.set_voice_mode(VoiceMode::Listen).await {
                return CommandOutcome::Rejected { error };
            }
        }
        CommandOutcome::Accepted
    }

    /// Puts the microphone in `mode`, for `voice.ptt`.
    async fn set_voice_mode(&self, mode: VoiceMode) -> Result<(), CommandError> {
        self.voice
            .set_mode(mode)
            .await
            .map_err(|error| CommandError::VoiceUnavailable {
                reason: error.to_string(),
            })
    }
}

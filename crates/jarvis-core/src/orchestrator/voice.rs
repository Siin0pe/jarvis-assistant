//! The voice's events and direct commands (spec §6.1, §6.2): the wake word
//! wakes Jarvis, a spoken request starts a turn or runs a direct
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

use jarvis_protocol::{Event, Lang, ListenState, TurnId, VoiceEvent, WakeSource};
use tokio::task::JoinHandle;

use super::Orchestrator;
use super::said::Speech;
use super::spoken::SpokenAt;
use super::voice_replies::is_test_speech;
use crate::DirectCommand;
use crate::direct_command::{without_hesitations, without_name};
use crate::listen::{FollowUp, Heard, Said};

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

    async fn on_voice(self: &Arc<Self>, event: VoiceEvent) {
        match event {
            VoiceEvent::Wake => {
                // Called by his name: a request of its own follows.
                self.close_request();
                self.listen.wake(WakeSource::WakeWord).await;
            }
            VoiceEvent::Final {
                text,
                lang,
                speech_start_ms,
                speech_end_ms,
            } => {
                let spoken = SpokenAt {
                    start_ms: speech_start_ms,
                    end_ms: speech_end_ms,
                };
                self.on_final(text, lang, spoken).await;
            }
            VoiceEvent::Partial { text } => self.listen.partial(text),
            VoiceEvent::StopHeard {
                turn_id,
                speech_start_ms,
            } => self.interrupt_heard(&turn_id, speech_start_ms).await,
            VoiceEvent::BargeIn => {
                // First: the listening may wait for a transition under way,
                // and he would speak meanwhile.
                self.cut_voice().await;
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
                let (speech, to_come) = {
                    let mut shared = self.shared.lock();
                    (
                        shared.question_ended(&turn_id),
                        shared.said.has_question_of(&turn_id),
                    )
                };
                // The words before a question end just ahead of it: he goes
                // on, and the question's own end, or its silence, follows.
                if !to_come {
                    self.on_silence(turn_id, speech).await;
                }
            }
            VoiceEvent::TtsSilent { turn_id } if is_test_speech(&turn_id) => {}
            VoiceEvent::TtsSilent { turn_id } => self.on_never_sounded(turn_id).await,
            VoiceEvent::Health { health } => {
                self.bus.publish(None, Event::VoiceHealth { health });
            }
            VoiceEvent::SpeechStart => self.listen.on_speech_start().await,
            VoiceEvent::Released { press } => self.listen.voice_released(press).await,
        }
    }

    /// A final transcript: judged while Jarvis is busy, else a rest, a
    /// request or a stop outside a window, then the partial text cleared.
    async fn on_final(self: &Arc<Self>, text: String, lang: Lang, spoken: SpokenAt) {
        if self.calls_over_a_card(&text).await {
            // No answer to the card and no request to take its place.
            self.await_answer().await;
        } else if self.judged_while_busy(&text).await {
            self.judge_spoken(text, lang, spoken);
        } else {
            let heard = self.hears(&text, spoken).await;
            if heard == Heard::AsRest {
                self.on_rest(text, lang, spoken).await;
            } else if heard == Heard::Request {
                self.on_said(text, lang, spoken).await;
            } else if self.stops_outside_window(&text).await {
                tracing::debug!("stop outside a listening window");
                self.interrupt_said(spoken.end_ms).await;
            } else {
                // Never the transcript: it is what the user said (ENF-10).
                tracing::info!(state = ?self.listen.state(), "not a request, voice ignored");
            }
        }
        // The final request replaces the partial text shown.
        self.bus.publish(
            None,
            Event::ListenPartial {
                text: String::new(),
            },
        );
        // A request that closed the window and started nothing
        // leaves nothing to end the listening.
        self.listen.settle().await;
    }

    /// Whether `text` is Jarvis's name and nothing else, said while a card
    /// waits: he is called back to it (ADR-0197).
    async fn calls_over_a_card(&self, text: &str) -> bool {
        let said = without_hesitations(text);
        !said.is_empty() && without_name(&said).is_empty() && self.open_card().await.is_some()
    }

    /// What `text`, said at `spoken`, is to Jarvis: the rest of the last
    /// request, or one the listening window hears.
    pub(super) async fn hears(&self, text: &str, spoken: SpokenAt) -> Heard {
        match DirectCommand::recognize(text) {
            // « Le fichier notes.txt… tu peux le supprimer »: with no card
            // to answer, these words are for the model, joined or not. What is
            // begun once a card asked is never joined (`opens_card`).
            None | Some(DirectCommand::ConfirmStep(_)) => {}
            Some(_) => self.close_request(),
        }
        let said = self.said(text).await;
        // A flow of speech or a sound is left to the window's own rules.
        if matches!(said.follow_up, FollowUp::Command | FollowUp::Reply)
            && self.goes_on(spoken.start_ms)
        {
            self.listen.hears_rest(said).await
        } else if self.listen.hears_final(said).await {
            Heard::Request
        } else {
            Heard::No
        }
    }

    /// The voice made no sound of `turn_id`: the answer shows whole. Of a
    /// card's question, no part of the answer, the card alone asks from now
    /// on, as when the voice is off.
    async fn on_never_sounded(&self, turn_id: TurnId) {
        let speech = self.shared.lock().question_never_sounded(&turn_id);
        if speech == Speech::Answer {
            self.bus
                .publish(Some(turn_id), Event::SpeechSentence { end: None });
        } else {
            self.on_silence(turn_id, speech).await;
        }
    }

    /// Jarvis is silent, done with `speech`, handed to the voice under
    /// `turn_id`. An answer is an exchange: the automatic pause counts from
    /// its end, and Jarvis listens without the wake word for a while. While
    /// a card waits, any speech that ends leaves the window its answer comes
    /// in.
    async fn on_silence(&self, turn_id: TurnId, speech: Speech) {
        if self.open_card().await.is_some() {
            self.await_answer().await;
        } else if speech != Speech::Answer && self.running_turn().await.is_some() {
            self.listen.on_question_outlived().await;
        } else {
            self.listen.on_answer_spoken().await;
        }
        self.bus
            .publish(Some(turn_id), Event::SpeechState { speaking: false });
        // The voice says no more of a turn it read once its question is cut:
        // the rest of the answer shows.
        if speech == Speech::CutQuestion {
            let read = self.shared.lock().said.read_turn().cloned();
            if read.is_some() {
                self.bus.publish(read, Event::SpeechSentence { end: None });
            }
        }
    }

    /// Opens the window of the open card's answer. A click may close the
    /// card meanwhile, its turn telling the listening first: the window
    /// closes again.
    async fn await_answer(&self) {
        self.listen.on_question().await;
        if self.open_card().await.is_none() {
            self.listen.on_question_answered().await;
        }
    }

    /// Stops the voice: a question it was saying was not heard whole
    /// (ADR-0106). Marked first, as its `tts.ended` follows.
    pub(super) async fn cut_voice(&self) {
        self.shared.lock().question_cut();
        self.voice.stop().await;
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
        self.cut_voice().await;
        // Ahead of the `tts.ended` of what was cut: the transcript may
        // come first.
        self.await_answer().await;
    }

    /// What `text` is if a window an answer opened hears it: a direct
    /// command always answers (« merci », « stop », « oui »), and so does
    /// what answers the open card only (« d'accord », « annule »); anything
    /// else is read by [`Said::read`].
    async fn said(&self, text: &str) -> Said {
        if DirectCommand::recognize(text).is_some()
            || self.agreement(text).await.is_some()
            || self.refusal(text).await.is_some()
        {
            return Said::as_read(text, FollowUp::Command);
        }
        Said::read(text)
    }

    /// Whether `text`, heard awake outside a listening window, is
    /// « stop » to the turn that runs. In a pause, or with no turn, it is
    /// another voice (EF-25).
    async fn stops_outside_window(&self, text: &str) -> bool {
        self.listen.state() == ListenState::Active
            && DirectCommand::recognize(text) == Some(DirectCommand::Interrupt)
            && self.running_turn().await.is_some()
    }

    /// « Arrêter » (`conversation.suspend`): silences Jarvis, pauses
    /// listening, then interrupts the turn that runs, and keeps the
    /// conversation (ADR-0127).
    ///
    /// The voice first: a listening transition under way would delay it.
    /// The turn last: what is said while it ends is no longer a request.
    pub(super) async fn suspend(&self) {
        self.close_request();
        self.cut_voice().await;
        self.listen.pause().await;
        self.interrupt_current().await;
        // After the turn's end: what it declared is forgotten too.
        self.forget_awaited();
    }
}

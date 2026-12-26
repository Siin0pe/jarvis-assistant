//! What one running turn says aloud: its answer sentences, a confirmation
//! card's announcement, and a cancellable wait announcement (ADR-0118).

use std::sync::Arc;

use jarvis_protocol::{Event, Lang, VoiceLink};
use tokio_util::sync::CancellationToken;

use super::speech::SpeechFilter;
use super::spoken_question;
use super::tool_names::ToolNames;
use super::turn_log::TurnLog;
use crate::sentence::Sentence;

/// Drives the voice output for a single running turn.
pub(super) struct TurnSpeech {
    voice: Arc<dyn VoiceLink>,
    lang: Lang,
    filter: SpeechFilter,
    /// The voice refused a sentence: the rest of the turn goes on in text,
    /// with one warning rather than one per sentence.
    voice_failed: bool,
    /// The voice took a sentence of this turn: it is told when the turn
    /// ends (`end_turn`), so it sends `tts.ended` after the last sound.
    spoke: bool,
    /// Where the last sentence handed to the voice ends in the answer.
    reached: u32,
}

impl TurnSpeech {
    pub(super) fn new(voice: Arc<dyn VoiceLink>, lang: Lang, names: Arc<ToolNames>) -> Self {
        Self {
            voice,
            lang,
            filter: SpeechFilter::new(names),
            voice_failed: false,
            spoke: false,
            reached: 0,
        }
    }

    /// Speaks a sentence of the model's answer, which ends at `end` in it,
    /// without its Markdown, when the voice is on and the turn goes on.
    pub(super) async fn speak(
        &mut self,
        log: &TurnLog,
        cancel: &CancellationToken,
        sentence: &Sentence,
        end: u32,
    ) {
        if !self.can_speak(log, cancel) {
            return;
        }
        let Some(text) = self.filter.speakable_next(sentence) else {
            return;
        };
        self.say(log, text, end, None).await;
    }

    /// Asks aloud a confirmation card's `announcement`, without what a voice
    /// does not read; when that cuts any of it, the question says that the
    /// answer is given on screen (ADR-0156). Returns whether the voice took
    /// it.
    pub(super) async fn speak_question(
        &mut self,
        log: &TurnLog,
        cancel: &CancellationToken,
        announcement: &str,
    ) -> bool {
        if !self.can_speak(log, cancel) {
            return false;
        }
        let text = spoken_question::question(announcement, self.lang);
        // Not in the answer: it shows no more of it.
        let end = self.reached;
        self.say(log, text, end, None).await
    }

    /// Speaks a sentence of Jarvis's own (a wait announcement) through a
    /// filter of its own: an open code block in the answer cannot mute it.
    /// The voice drops it when `still_relevant` is cancelled before it plays.
    pub(super) async fn speak_own(
        &mut self,
        log: &TurnLog,
        cancel: &CancellationToken,
        sentence: &str,
        still_relevant: CancellationToken,
    ) {
        if !self.can_speak(log, cancel) {
            return;
        }
        let Some(text) = SpeechFilter::default().speakable(sentence) else {
            return;
        };
        // Not in the answer: it shows no more of it.
        let end = self.reached;
        self.say(log, text, end, Some(still_relevant)).await;
    }

    /// Tells the voice that the turn has no more sentences, once, when it
    /// took one: its `tts.ended` then follows the turn's last sound. When
    /// the voice is on and took none (the answer had nothing to read), the
    /// HUD is told it reads none of it, so the answer shows whole.
    pub(super) async fn end(&self, log: &TurnLog) {
        if self.spoke {
            self.voice.end_turn(log.turn_id.clone()).await;
            return;
        }
        let shared = log.shared.lock();
        if shared.is_open(&log.turn_id) && shared.config.settings.voice_output && !self.voice_failed
        {
            log.publish(Event::SpeechSentence { end: None });
        }
    }

    /// Whether a sentence of this turn may be spoken: the turn is still open
    /// and uncancelled, the voice is on, and it has not refused a sentence
    /// already.
    fn can_speak(&self, log: &TurnLog, cancel: &CancellationToken) -> bool {
        if cancel.is_cancelled() || self.voice_failed {
            return false;
        }
        let shared = log.shared.lock();
        shared.is_open(&log.turn_id) && shared.config.settings.voice_output
    }

    /// Hands one sentence to the voice, recorded first with where it ends in
    /// the answer, so its `tts.sentence` finds it. A voice failure is logged
    /// once: the rest of the turn goes on in text, the HUD showing it as it
    /// comes. Returns whether the voice took the sentence.
    async fn say(
        &mut self,
        log: &TurnLog,
        text: String,
        end: u32,
        still_relevant: Option<CancellationToken>,
    ) -> bool {
        let turn_id = &log.turn_id;
        self.reached = self.reached.max(end);
        if !log.shared.lock().said(turn_id, self.reached) {
            return false;
        }
        let outcome = match still_relevant {
            Some(token) => {
                self.voice
                    .speak_while(text, turn_id.clone(), self.lang, token)
                    .await
            }
            None => self.voice.speak(text, turn_id.clone(), self.lang).await,
        };
        match outcome {
            Ok(()) => {
                self.spoke = true;
                true
            }
            Err(err) => {
                self.voice_failed = true;
                tracing::warn!(
                    turn_id = %turn_id.as_str(),
                    error = %err,
                    "cannot speak: the rest of the answer is only shown"
                );
                log.publish_if_open(Event::SpeechSentence { end: None });
                false
            }
        }
    }
}

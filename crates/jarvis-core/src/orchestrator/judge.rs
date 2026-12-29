//! The short model request that judges a sentence heard while Jarvis thinks
//! or speaks, and what each answer does.

use std::sync::Arc;

use jarvis_protocol::{Lang, SpokenIntent};

use super::Orchestrator;
use super::running::Slot;
use super::spoken::SpokenAt;
use crate::listen::{FollowUp, Heard, Said};

impl Orchestrator {
    /// Whether `text`, heard while a turn runs or Jarvis speaks, goes to the
    /// short intent request: not an open card's answer, and not a remaining
    /// direct command (the single word « stop » still cuts at once without
    /// the model).
    pub(super) async fn judged_while_busy(&self, text: &str) -> bool {
        self.listen.busy()
            && self.listen.state() == jarvis_protocol::ListenState::Active
            && self.open_card().await.is_none()
            && crate::DirectCommand::recognize(text).is_none()
    }

    /// Sends `text` to the judge in a task of its own, so the voice's events
    /// and the running turn never wait for it.
    pub(super) fn judge_spoken(self: &Arc<Self>, text: String, lang: Lang, spoken: SpokenAt) {
        let orchestrator = Arc::clone(self);
        tokio::spawn(async move {
            let model = orchestrator.profiles.active().name.as_str().to_owned();
            let intent = orchestrator.judge.judge(&model, &text, lang).await;
            orchestrator.apply_intent(intent, text, lang, spoken).await;
        });
    }

    /// Applies the judge's answer to the turn that still runs, if any.
    async fn apply_intent(
        &self,
        intent: Option<SpokenIntent>,
        text: String,
        lang: Lang,
        spoken: SpokenAt,
    ) {
        let said = Said::as_read(&text, FollowUp::Reply);
        match intent {
            Some(SpokenIntent::Stop) => {
                self.listen.forget_transcript(said).await;
                self.close_request();
                self.interrupt_said(spoken.end_ms).await;
            }
            Some(SpokenIntent::Pause) => {
                self.listen.forget_transcript(said).await;
                if self.turn_started_after(spoken.end_ms).await {
                    return;
                }
                self.close_request();
                self.interrupt_said(spoken.end_ms).await;
                self.pause(lang).await;
            }
            Some(SpokenIntent::Request) => {
                if self.turn_started_after(spoken.end_ms).await {
                    self.listen.forget_transcript(said).await;
                    return;
                }
                match self.hears(&text, spoken).await {
                    Heard::AsRest => self.on_rest(text, lang, spoken).await,
                    Heard::Request => self.on_said(text, lang, spoken).await,
                    Heard::No => {}
                }
            }
            Some(SpokenIntent::Nothing) | None => {
                self.listen.forget_transcript(said).await;
                self.listen.settle().await;
            }
        }
    }

    /// Whether the running turn began after the speech the judge was given:
    /// a late answer from an earlier sentence must not touch it.
    async fn turn_started_after(&self, said_at_ms: jarvis_protocol::Timestamp) -> bool {
        let running = self.running.lock().await;
        matches!(&*running, Slot::Turn(current) if current.started_at_ms > said_at_ms)
    }
}

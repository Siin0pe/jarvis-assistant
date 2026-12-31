//! The short model request that judges a sentence heard while Jarvis thinks
//! or speaks, and what each answer does.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{CommandError, Lang, NoticeLevel, SpokenIntent, Timestamp, UserInput};

use super::Orchestrator;
use super::confirmation::Confirmation;
use super::running::Slot;
use super::spoken::SpokenAt;
use crate::events::Delivery;
use crate::listen::Sentence;

/// How long the judge may take before its sentence is given up: ENF-01's
/// 90th percentile for a first word, not measured on this request
/// (`docs/rules/numbers.md`).
const JUDGE_TIMEOUT: Duration = Duration::from_secs(3);

impl Orchestrator {
    /// Whether `text`, heard while a turn runs or Jarvis speaks, goes to the
    /// short intent request: not an open card's answer, and not a
    /// direct command (the single word « stop » still cuts at once without
    /// the model).
    pub(super) async fn judged_while_busy(&self, text: &str) -> bool {
        self.listen.busy()
            && self.listen.state() == jarvis_protocol::ListenState::Active
            && self.open_card().await.is_none()
            && crate::DirectCommand::recognize(text).is_none()
    }

    /// Sends `text` to the judge in a task of its own, so the voice's events
    /// and the running turn never wait for it. Its utterance is consumed
    /// first: the next one is not this answer's.
    pub(super) async fn judge_spoken(
        self: &Arc<Self>,
        text: String,
        lang: Lang,
        spoken: SpokenAt,
        order: u64,
    ) {
        let sentence = self.listen.take_judged(Self::said(&text)).await;
        let orchestrator = Arc::clone(self);
        tokio::spawn(async move {
            let model = orchestrator.profiles.active().name.as_str().to_owned();
            let judged = orchestrator.judge.judge(&model, &text, lang);
            // Past the deadline the request is dropped, which closes it.
            let intent = tokio::time::timeout(JUDGE_TIMEOUT, judged)
                .await
                .ok()
                .flatten();
            orchestrator
                .apply_intent(intent, text, lang, spoken, order, sentence)
                .await;
        });
    }

    /// Applies the judge's answer, unless something said later did already.
    async fn apply_intent(
        &self,
        intent: Option<SpokenIntent>,
        text: String,
        lang: Lang,
        spoken: SpokenAt,
        order: u64,
        sentence: Sentence,
    ) {
        if self.superseded(&*self.running.lock().await, spoken.end_ms, order) {
            return;
        }
        match intent {
            // The turn goes on (ADR-0195), and the user knows the sentence
            // did nothing.
            None => self.tell_dropped(Confirmation::NotJudged, lang),
            Some(SpokenIntent::Stop) => {
                self.interrupt_said(spoken.end_ms, Some(order)).await;
            }
            Some(SpokenIntent::Pause) => {
                // Not once a later turn runs: it would be paused over.
                if self.interrupt_said(spoken.end_ms, Some(order)).await {
                    self.pause().await;
                }
            }
            Some(SpokenIntent::Request) => {
                if self.listen.hears_judged(sentence).await {
                    self.request(text, lang, spoken, Some(order)).await;
                } else {
                    self.tell_dropped(Confirmation::NotTaken, lang);
                }
            }
            Some(SpokenIntent::Nothing) => {}
        }
        self.listen.settle().await;
    }

    /// Shows that a sentence was dropped. Never said aloud: the voice would
    /// talk over the running turn, and its echo would be judged in turn.
    fn tell_dropped(&self, why: Confirmation, lang: Lang) {
        self.bus
            .notify(NoticeLevel::Warning, why.text(lang), Delivery::Shown);
    }

    /// Starts the turn of a request the judge found, unless superseded:
    /// checked under the lock that launches it, so a stop or a request that
    /// came while the answer applied is not undone.
    pub(super) async fn start_judged(
        &self,
        input: UserInput,
        at: SpokenAt,
        order: u64,
    ) -> Result<(), CommandError> {
        let running = self.running.lock().await;
        if self.superseded(&running, at.end_ms, order) {
            return Ok(());
        }
        self.start_in(running, input, Some(at), None)
            .await
            .map(drop)
    }

    /// Whether something said or typed after the speech that ended at
    /// `said_at_ms` already runs, or Jarvis was stopped since sentence
    /// `order` came: a late answer must not undo it.
    fn superseded(&self, running: &Slot, said_at_ms: Timestamp, order: u64) -> bool {
        matches!(running, Slot::Turn(current) if current.asked_at_ms > said_at_ms)
            || self.shared.lock().stopped_upto >= order
    }
}

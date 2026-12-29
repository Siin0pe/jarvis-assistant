//! The mock speech judge: plays its answers in order and records the texts.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::Notify;

use crate::traits::{SpeechJudge, SpokenIntent};
use crate::voice::Lang;

/// Holds one judge answer until the test releases it.
pub struct JudgeGate {
    called: Notify,
    release: Notify,
    open: AtomicBool,
}

impl Default for JudgeGate {
    fn default() -> Self {
        Self {
            called: Notify::new(),
            release: Notify::new(),
            open: AtomicBool::new(false),
        }
    }
}

impl std::fmt::Debug for JudgeGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JudgeGate")
            .field("open", &self.open.load(Ordering::Acquire))
            .finish_non_exhaustive()
    }
}

impl JudgeGate {
    /// Waits until the judge holds the answer this gate applies to.
    pub async fn called(&self) {
        self.called.notified().await;
    }

    /// Lets the judge give its answer.
    pub fn release(&self) {
        self.open.store(true, Ordering::Release);
        self.release.notify_one();
    }
}

/// A judge that gives the queued answers, one per call. An empty queue
/// answers `Request`, as an ordinary sentence would start a request; a
/// queued `None` stands for a judge that cannot answer.
#[derive(Debug, Default)]
pub struct MockSpeechJudge {
    answers: Mutex<VecDeque<Option<SpokenIntent>>>,
    calls: Mutex<Vec<(String, Lang)>>,
    gates: Mutex<VecDeque<Arc<JudgeGate>>>,
}

impl MockSpeechJudge {
    /// A judge that gives `answers`, one per request.
    #[must_use]
    pub fn new(answers: Vec<Option<SpokenIntent>>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            calls: Mutex::default(),
            gates: Mutex::default(),
        }
    }

    /// Queues the next answer.
    pub fn queue(&self, answer: Option<SpokenIntent>) {
        self.answers.lock().push_back(answer);
    }

    /// Holds the next judge call until the returned gate is released.
    #[must_use]
    pub fn gate_next(&self) -> Arc<JudgeGate> {
        let gate = Arc::new(JudgeGate::default());
        self.gates.lock().push_back(Arc::clone(&gate));
        gate
    }

    /// The texts judged so far, with their language.
    pub fn calls(&self) -> Vec<(String, Lang)> {
        self.calls.lock().clone()
    }
}

#[async_trait]
impl SpeechJudge for MockSpeechJudge {
    async fn judge(&self, _model: &str, text: &str, lang: Lang) -> Option<SpokenIntent> {
        self.calls.lock().push((text.to_owned(), lang));
        let answer = match self.answers.lock().pop_front() {
            Some(answer) => answer,
            None => Some(SpokenIntent::Request),
        };
        let gate = self.gates.lock().pop_front();
        if let Some(gate) = gate {
            gate.called.notify_one();
            while !gate.open.load(Ordering::Acquire) {
                gate.release.notified().await;
            }
        }
        answer
    }
}

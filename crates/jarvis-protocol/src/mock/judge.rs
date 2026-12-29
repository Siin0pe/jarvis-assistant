//! The mock speech judge: plays its answers in order and records the texts.

use std::collections::VecDeque;

use async_trait::async_trait;
use parking_lot::Mutex;

use crate::traits::{SpeechJudge, SpokenIntent};
use crate::voice::Lang;

/// A judge that gives the queued answers, one per call. An empty queue
/// answers `Request`, as an ordinary sentence would start a request; a
/// queued `None` stands for a judge that cannot answer.
#[derive(Debug, Default)]
pub struct MockSpeechJudge {
    answers: Mutex<VecDeque<Option<SpokenIntent>>>,
    calls: Mutex<Vec<(String, Lang)>>,
}

impl MockSpeechJudge {
    /// A judge that gives `answers`, one per request.
    #[must_use]
    pub fn new(answers: Vec<Option<SpokenIntent>>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            calls: Mutex::default(),
        }
    }

    /// Queues the next answer.
    pub fn queue(&self, answer: Option<SpokenIntent>) {
        self.answers.lock().push_back(answer);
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
        match self.answers.lock().pop_front() {
            Some(answer) => answer,
            None => Some(SpokenIntent::Request),
        }
    }
}

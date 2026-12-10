//! The mock chat model: plays its answers in order and records the requests.

use std::collections::VecDeque;

use async_trait::async_trait;
use parking_lot::Mutex;

use crate::chat::{ChatError, ChatEvent, ChatRequest};
use crate::traits::{AnswerStream, ChatModel};

/// One scripted answer of [`MockChatModel`].
#[derive(Debug, Clone)]
pub enum MockAnswer {
    /// These events, then the end of the stream.
    Events(Vec<ChatEvent>),
    /// These events, then nothing more: the stream hangs until dropped.
    Hang(Vec<ChatEvent>),
    /// The request fails.
    Fail(ChatError),
}

/// A model that plays its answers in order and records the requests.
#[derive(Debug, Default)]
pub struct MockChatModel {
    answers: Mutex<VecDeque<MockAnswer>>,
    requests: Mutex<Vec<ChatRequest>>,
}

impl MockChatModel {
    /// A model that gives `answers`, one per request.
    #[must_use]
    pub fn new(answers: Vec<MockAnswer>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            requests: Mutex::default(),
        }
    }

    /// The requests received so far.
    pub fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().clone()
    }
}

#[async_trait]
impl ChatModel for MockChatModel {
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        self.requests.lock().push(request.clone());
        let answer = self.answers.lock().pop_front();
        match answer {
            Some(MockAnswer::Events(events)) => Ok(Box::new(ScriptedAnswer {
                events: events.into(),
                hang: false,
            })),
            Some(MockAnswer::Hang(events)) => Ok(Box::new(ScriptedAnswer {
                events: events.into(),
                hang: true,
            })),
            Some(MockAnswer::Fail(error)) => Err(error),
            None => Err(ChatError::Protocol("no scripted answer left".to_owned())),
        }
    }
}

struct ScriptedAnswer {
    events: VecDeque<ChatEvent>,
    hang: bool,
}

#[async_trait]
impl AnswerStream for ScriptedAnswer {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        match self.events.pop_front() {
            Some(event) => Ok(Some(event)),
            None if self.hang => std::future::pending().await,
            None => Ok(None),
        }
    }
}

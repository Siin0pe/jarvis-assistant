//! What Jarvis says in one go under several ids: a card's question is spoken
//! under an id of its own, behind the words of the turn that asks it
//! (ADR-0251). For what the user says over him, and for his echo, they are
//! one speech, the turn's.

use jarvis_protocol::TurnId;

/// The speech Jarvis was given last.
#[derive(Debug, Default)]
pub(super) struct OneSpeech {
    /// The turn it belongs to.
    turn: Option<TurnId>,
    /// More words may come: the turn's end was not told.
    open: bool,
    /// The other ids it is spoken under: the turn's questions.
    behind: Vec<TurnId>,
}

impl OneSpeech {
    /// Jarvis is given words for `id`: a part of the turn's speech while it
    /// is open, another speech otherwise.
    pub(super) fn said(&mut self, id: &TurnId) {
        if self.turn.as_ref() == Some(id) {
            self.open = true;
        } else if !self.open {
            *self = Self {
                // Copies, here and below: the turn's id outlives the call.
                turn: Some(id.clone()),
                open: true,
                behind: Vec::new(),
            };
        } else if !self.behind.contains(id) {
            self.behind.push(id.clone());
        }
    }

    /// The core told the end of `id`: no more words of the turn come.
    pub(super) fn ended(&mut self, id: &TurnId) {
        if self.turn.as_ref() == Some(id) {
            self.open = false;
        }
    }

    /// The voice of `id` stopped: with nothing behind it, it was cut.
    pub(super) fn silent(&mut self, id: &TurnId) {
        if self.behind.is_empty() {
            self.ended(id);
        }
    }

    /// The turn whose speech `id` is a part of, `id` itself otherwise.
    pub(super) fn turn_of(&self, id: &TurnId) -> TurnId {
        self.turn
            .as_ref()
            .filter(|_| self.behind.contains(id))
            .unwrap_or(id)
            .clone()
    }
}

//! A spoken request that goes on after the voice closed it (ADR-0133): the
//! user paused in the middle of a sentence, its start went to the model, and
//! the rest comes as an utterance of its own. When that speech began soon
//! enough and before any answer, the rest is joined to the start: the new
//! turn replaces the last one with the whole request.
//!
//! What counts is when the speech began (`speech_start_ms` of
//! `voice.final`), not when its transcript comes: meanwhile the turn may
//! have answered, been cut by a barge-in, or ended.

use std::time::Duration;

use jarvis_protocol::{Millis, ModelProfile, Timestamp, Turn, TurnContext, TurnStatus, UserInput};

use super::Orchestrator;
use super::state::{OpenRequest, Shared, SpokenAt};

/// Longest time from a turn's start to speech that goes on with its
/// request: past it, speech is a request of its own. ENF-01's 90th
/// percentile for the first word: an answer has begun by then.
const RESUMES_WITHIN: Duration = Duration::from_secs(3);

/// How many utterances in a row are joined to a request. The joined ones do
/// not count towards the requests heard without « Jarvis », so this bounds
/// what a television adds to one; the same number.
const JOINED_IN_A_ROW: u8 = 3;

/// Whether the turn may be replaced by a longer request: no tool ran or was
/// refused, which a second turn would do again.
fn may_go_on(turn: &Turn) -> bool {
    turn.tool_calls.is_empty()
        && match turn.status {
            TurnStatus::Running | TurnStatus::Interrupted | TurnStatus::Done => true,
            // A card is open, or an error was told: an answer already.
            TurnStatus::WaitingPermission | TurnStatus::Failed => false,
        }
}

impl Shared {
    /// The open request that speech begun at `start_ms` goes on with, and
    /// its turn.
    fn resumed(&self, start_ms: Timestamp) -> Option<(&OpenRequest, &Turn)> {
        let open = self.open_request.as_ref()?;
        let turn = self
            .session
            .last()
            .filter(|turn| turn.id == open.turn_id && may_go_on(turn))?;
        let unanswered = open.answered_at_ms.is_none_or(|at| at > start_ms);
        (unanswered
            && open.joined < JOINED_IN_A_ROW
            && start_ms.since(turn.started_at_ms) <= Millis::of(RESUMES_WITHIN))
        .then_some((open, turn))
    }

    /// Opens a turn ([`begin`](Self::begin)) for `input`, said at `spoken`
    /// when it was: joined to the request it goes on with. The previous turn
    /// has ended, so all its tool calls are known.
    pub(super) fn begin_request(
        &mut self,
        mut input: UserInput,
        profile: ModelProfile,
        spoken: Option<SpokenAt>,
    ) -> TurnContext {
        let mut joined = 0;
        if let (UserInput::Voice { text, .. }, Some(spoken)) = (&mut input, spoken)
            && let Some((open, turn)) = self.resumed(spoken.start_ms)
        {
            *text = format!("{} {text}", turn.input.text().trim_end());
            joined = open.joined.saturating_add(1);
        }
        let said = matches!(input, UserInput::Voice { .. });
        let context = self.begin(input, profile, spoken.map(|spoken| spoken.end_ms));
        self.open_request = said.then(|| OpenRequest {
            turn_id: context.turn.id.clone(),
            answered_at_ms: None,
            joined,
        });
        context
    }
}

impl Orchestrator {
    /// Whether speech begun at `start_ms` goes on with the last request.
    pub(super) fn goes_on(&self, start_ms: Timestamp) -> bool {
        self.shared.lock().resumed(start_ms).is_some()
    }

    /// The user turned to something else (« Jarvis », the push-to-talk key,
    /// a direct command, a turn cut by hand): what they say next is a
    /// request of its own.
    pub(super) fn close_request(&self) {
        self.shared.lock().open_request = None;
    }
}

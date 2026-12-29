//! A spoken request that goes on after the voice closed it (ADR-0133): the
//! user paused in the middle of a sentence, its start went to the model, and
//! the rest comes as an utterance of its own. When that speech began soon
//! enough and before any answer, the rest is joined to the start: the new
//! turn replaces the last one with the whole request.
//!
//! What counts is when the speech began (`speech_start_ms` of
//! `voice.final`), not when its transcript comes: meanwhile the turn may
//! have answered, been cut by a barge-in, or ended.

mod en;
mod fr;

use std::time::Duration;

use jarvis_protocol::stop_words::{OverVoice, STOP_PHRASES};
use jarvis_protocol::{
    CommandError, Lang, Millis, ModelProfile, Timestamp, ToolCall, Turn, TurnContext, TurnStatus,
    UserInput,
};

use super::Orchestrator;
use super::spoken::SpokenAt;
use super::state::{OpenRequest, Shared};
use super::turn_log::TurnLog;
use crate::direct_command::{Refusal, StepVerb, without_hesitations, without_name, words};
use crate::sessions::only_loads;

/// Longest time from a turn's start to speech that goes on with its
/// request: past it, speech is a request of its own. ENF-01's 90th
/// percentile for the first word: an answer has begun by then.
const RESUMES_WITHIN: Duration = Duration::from_secs(3);

/// How long a stopped engine has to end, from the specification (§6.2).
const ENDS_WITHIN: Duration = Duration::from_millis(200);

/// How many utterances in a row go on with a request. They do not count towards
/// the requests heard without « Jarvis », so this bounds what a television
/// adds to one; the same number.
const RESTS_IN_A_ROW: u8 = 3;

/// Whether `word`, without accents, cuts Jarvis said alone: « stop »,
/// « arrête ». The other stops open a request too (« silence radio… »).
fn cuts(word: &str) -> bool {
    STOP_PHRASES
        .iter()
        .filter(|(_, over)| matches!(over, OverVoice::Cuts | OverVoice::CutsReadWhole))
        .any(|(phrase, _)| words(phrase) == [word])
}

/// Whether `rest`, in `lang`, takes back the request it follows.
fn takes_back(rest: &str, lang: Lang) -> bool {
    // « ne le supprime pas », « tu peux annuler ».
    if matches!(
        Refusal::recognize(rest),
        Some(Refusal::Plain | Refusal::Verb(StepVerb::Cancel))
    ) {
        return true;
    }
    let heard = without_hesitations(rest);
    let words: Vec<&str> = heard
        .iter()
        .map(String::as_str)
        .skip_while(|word| is_sound(word))
        .collect();
    let Some(&first) = words.first() else {
        return false;
    };
    if cuts(first) {
        return true;
    }
    match lang {
        Lang::Fr => fr::takes_back(&words),
        Lang::En => en::takes_back(&words),
    }
}

/// Whether `word` is a sound of hesitation before a request taken back.
fn is_sound(word: &str) -> bool {
    fr::SOUNDS.contains(&word) || en::SOUNDS.contains(&word)
}

/// The whole request: `start` then `rest`, or `rest` alone when it says all
/// of `start` again: someone who hesitates begins the sentence again
/// (« est-ce que t'as déjà… est-ce que t'as déjà vu la mer »), whose last
/// word may be cut in its middle (« t'as dé »). A part of `start` said again
/// is kept, as it may be meant: « note le code vingt… vingt trente ».
fn joined(start: &str, rest: &str) -> String {
    let said = without_hesitations(start);
    let again = without_hesitations(rest);
    let begun_again = match without_name(&said) {
        [] => false,
        [only] => again.first() == Some(only),
        [first @ .., cut] => {
            again.starts_with(first)
                && again
                    .get(first.len())
                    .is_some_and(|word| word.starts_with(cut.as_str()))
        }
    };
    if begun_again {
        rest.to_owned()
    } else {
        format!("{} {rest}", start.trim_end())
    }
}

/// Whether the turn may be replaced by a longer request: no tool ran or was
/// refused, which a second turn would do again. Loading one does nothing.
fn may_go_on(turn: &Turn) -> bool {
    turn.tool_calls.iter().all(|call| only_loads(&call.tool))
        && match turn.status {
            TurnStatus::Running | TurnStatus::Interrupted | TurnStatus::Done => true,
            // An error was told: an answer already. A turn whose card waits
            // is `Running`: `opens_card` marks its request answered.
            TurnStatus::WaitingPermission | TurnStatus::Failed => false,
        }
}

impl TurnLog {
    /// The engine called `call`, or was refused it, as the turn was being
    /// stopped: a longer request must not do it again.
    pub(super) fn called_late(&self, call: &ToolCall) {
        if only_loads(&call.tool) {
            return;
        }
        if let Some(open) = &mut self.shared.lock().open_request
            && open.turn_id == self.turn_id
        {
            open.acted = true;
        }
    }
}

impl Shared {
    /// The open request that speech begun at `start_ms` goes on with, and
    /// its turn. None when that start is not known: the speech opened on
    /// Jarvis's own voice, so he was answering.
    fn resumed(&self, start_ms: Option<Timestamp>) -> Option<(&OpenRequest, &Turn)> {
        let start_ms = start_ms?;
        let open = self.open_request.as_ref()?;
        let turn = self
            .session
            .last()
            .filter(|turn| turn.id == open.turn_id && may_go_on(turn))?;
        let unanswered = open.answered_at_ms.is_none_or(|at| at > start_ms);
        (unanswered
            && !open.acted
            && open.rests < RESTS_IN_A_ROW
            && start_ms.since(turn.started_at_ms) <= Millis::of(RESUMES_WITHIN))
        .then_some((open, turn))
    }

    /// Opens a turn ([`begin`](Self::begin)) for `input`, said at `spoken`
    /// when it was: joined to the request it goes on with, unless it takes
    /// that request back. The previous turn has ended, and its tool calls are
    /// known ([`settle_calls`](Orchestrator::settle_calls)).
    pub(super) fn begin_request(
        &mut self,
        mut input: UserInput,
        profile: ModelProfile,
        spoken: Option<SpokenAt>,
    ) -> TurnContext {
        let mut rests = 0;
        let mut whole = None;
        if let (UserInput::Voice { text, lang }, Some(spoken)) = (&mut input, spoken)
            && let Some((open, turn)) = self.resumed(spoken.start_ms)
        {
            rests = open.rests.saturating_add(1);
            // The model needs the request taken back to read « non, plutôt
            // vingt ».
            if !takes_back(text, *lang) {
                *text = joined(turn.input.text(), text);
                whole = Some(turn.id.clone());
            }
        }
        if let Some(start) = whole {
            self.session.replace(start);
        }
        let said = matches!(input, UserInput::Voice { .. });
        let context = self.begin(input, profile, spoken.map(|spoken| spoken.end_ms));
        self.open_request = said.then(|| OpenRequest {
            turn_id: context.turn.id.clone(),
            answered_at_ms: None,
            rests,
            acted: false,
        });
        context
    }
}

impl Orchestrator {
    /// Whether speech begun at `start_ms` goes on with the last request.
    pub(super) fn goes_on(&self, start_ms: Option<Timestamp>) -> bool {
        self.shared.lock().resumed(start_ms).is_some()
    }

    /// Waits, before speech begun at `start_ms` is joined to the request it
    /// goes on with, until the stopped turn has told every tool it called.
    /// One that does not end in time may have called one. No other request
    /// waits (ADR-0165).
    pub(super) async fn settle_calls(&self, start_ms: Option<Timestamp>) {
        if !self.goes_on(start_ms) {
            return;
        }
        let settled = tokio::time::timeout(ENDS_WITHIN, self.wait_draining()).await;
        if settled.is_err()
            && let Some(open) = &mut self.shared.lock().open_request
        {
            open.acted = true;
        }
    }

    /// Starts the turn of `input`, heard only because it goes on with the
    /// last request: outside the listening window, it is no request by
    /// itself. So it starts nothing when that turn called a tool meanwhile,
    /// and leaves it running unless it did so while it was being stopped.
    ///
    /// # Errors
    ///
    /// [`CommandError::UpdateInstalling`] while an update is installed.
    pub(super) async fn start_rest(
        &self,
        input: UserInput,
        spoken: SpokenAt,
    ) -> Result<(), CommandError> {
        let mut running = self.running.lock().await;
        if self.goes_on(spoken.start_ms) {
            if running.installing() {
                return Err(CommandError::UpdateInstalling);
            }
            self.end_turn_in(&mut running).await;
            self.settle_calls(spoken.start_ms).await;
            let profile = self.profiles.active();
            let context = {
                let mut shared = self.shared.lock();
                shared
                    .resumed(spoken.start_ms)
                    .is_some()
                    .then(|| shared.begin_request(input, profile, Some(spoken)))
            };
            if let Some(context) = context {
                self.launch(&mut running, context).await;
                return Ok(());
            }
        }
        tracing::info!("the last request went on without its rest, dropped");
        Ok(())
    }

    /// The user turned to something else (« Jarvis », the push-to-talk key,
    /// a direct command, a turn cut by hand): what they say next is a
    /// request of its own.
    pub(super) fn close_request(&self) {
        self.shared.lock().open_request = None;
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Lang;

    use super::{cuts, joined, takes_back};

    #[test]
    fn unsaid_over_voice_stops_do_not_change_request_continuation() {
        assert!(cuts("stop"));
        assert!(cuts("arrete"));
        assert!(!cuts("chut"));
        assert!(!cuts("attends"));
        assert!(!cuts("silence"));
        assert!(!takes_back("chut", Lang::Fr));
        assert!(!takes_back("silence radio", Lang::Fr));
        assert!(takes_back("stop", Lang::Fr));
        assert!(takes_back("arrête", Lang::Fr));
        // « attends » still takes back through `fr::TAKES_BACK`.
        assert!(takes_back("attends, cinq minutes", Lang::Fr));
    }

    #[test]
    fn a_sentence_begun_again_is_joined_once() {
        for (start, rest, whole) in [
            // The whole start, however short.
            (
                "Est-ce que t'as déjà",
                "est-ce que t'as déjà vu la mer ?",
                "est-ce que t'as déjà vu la mer ?",
            ),
            ("Mets un, euh…", "Mets un minuteur", "Mets un minuteur"),
            ("Jarvis, mets un", "mets un minuteur", "mets un minuteur"),
            // Its last word cut in its middle.
            (
                "Est-ce que t'as dé",
                "Est-ce que t'as déjà vu",
                "Est-ce que t'as déjà vu",
            ),
            // Only a part of it, which may be meant.
            (
                "Note le numéro quatre-vingt-dix",
                "quatre-vingt-dix douze",
                "Note le numéro quatre-vingt-dix quatre-vingt-dix douze",
            ),
            // Begun again in other words, or gone on with.
            (
                "Est-ce que t'as",
                "Est-ce que tu as vu",
                "Est-ce que t'as Est-ce que tu as vu",
            ),
            (
                "Le Bitcoin est à com",
                "bien aujourd'hui",
                "Le Bitcoin est à com bien aujourd'hui",
            ),
            ("Euh…", "quelle heure est-il", "Euh… quelle heure est-il"),
        ] {
            assert_eq!(joined(start, rest), whole);
        }
    }
}

//! A turn that goes round in circles: the same call, again and again, with
//! nothing new. The calls are read in the order the model asked for them,
//! those set aside before the plan included (they failed).

use std::hash::{DefaultHasher, Hash, Hasher};

use jarvis_protocol::{ToolCall, ToolContent};
use serde_json::Value;

use super::super::prompt;

/// Times in a row the same call gives the same result before the turn ends
/// (OpenHands' `action_observation`, docs/rules/numbers.md).
const SAME_RESULT: usize = 4;

/// Times in a row the same call fails, whatever it says, before the turn ends
/// (OpenHands' `action_error`, docs/rules/numbers.md).
const SAME_FAILURE: usize = 3;

/// What makes two calls the same: the tool and its arguments, compared as
/// JSON values, so the order of the keys does not count.
#[derive(Debug, PartialEq, Eq)]
struct Called {
    tool: String,
    arguments: Value,
}

/// A call of one answer, under the id the model gave it.
#[derive(Debug)]
pub(super) struct Tried {
    id: String,
    called: Called,
}

/// The calls of one answer to count: identical ones are a single try. Read
/// before the plan, which takes the calls.
pub(super) fn tries(calls: &[(String, ToolCall)]) -> Vec<Tried> {
    let mut tries: Vec<Tried> = Vec::with_capacity(calls.len());
    for (id, call) in calls {
        let twin = tries
            .iter()
            .any(|one| one.called.tool == call.tool && one.called.arguments == call.arguments);
        if !twin {
            tries.push(Tried {
                id: id.clone(),
                called: Called {
                    tool: call.tool.clone(),
                    arguments: call.arguments.clone(),
                },
            });
        }
    }
    tries
}

/// A digest of what a successful call gave: its text, and its images, which
/// the text does not tell apart.
pub(super) fn fingerprint(text: &str, content: &[ToolContent]) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    for part in content {
        if let ToolContent::Image { data, .. } = part {
            data.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// How a call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// It succeeded, with the result of this digest.
    Done(u64),
    /// It failed, was refused or was set aside.
    Failed,
}

/// The last call of the turn, and how many times in a row it ended the same.
#[derive(Debug, Default)]
pub(super) struct Repeats {
    last: Option<(Called, Ended)>,
    times: usize,
}

impl Repeats {
    /// Counts the `tries` of one answer: `done` holds the digest of each call
    /// that succeeded. A call of `loading` only waits for its tool's
    /// definition and is asked to come again: it does not count. Returns
    /// whether the turn repeats itself and must end.
    pub(super) fn note(
        &mut self,
        tries: Vec<Tried>,
        done: &[(String, u64)],
        loading: &[String],
    ) -> bool {
        for Tried { id, called } in tries {
            if loading.contains(&id) {
                continue;
            }
            let ended = done
                .iter()
                .find(|(done_id, _)| *done_id == id)
                .map_or(Ended::Failed, |&(_, digest)| Ended::Done(digest));
            let now = (called, ended);
            if self.last.as_ref() == Some(&now) {
                self.times += 1;
            } else {
                self.last = Some(now);
                self.times = 1;
            }
        }
        self.stuck()
    }

    /// What the last request of the turn, without tools, asks for: the end
    /// after a repetition, else after the steps' limit.
    pub(super) fn last_ask(&self) -> &'static str {
        if self.stuck() {
            prompt::REPEATED
        } else {
            prompt::WRAP_UP
        }
    }

    fn stuck(&self) -> bool {
        match self.last {
            Some((_, Ended::Done(_))) => self.times >= SAME_RESULT,
            Some((_, Ended::Failed)) => self.times >= SAME_FAILURE,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests;

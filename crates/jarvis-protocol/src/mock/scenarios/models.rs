//! The first start (JAR-37, for JAR-158): Jarvis finds no model, downloads
//! them one at a time, the user pauses and resumes, one download fails and
//! is tried again, then every model is ready.

use crate::event::{Event, EventEnvelope};
use crate::mock::models::{NEEDED, install};
use crate::model_install::{InstallPhase, ModelItemStatus};

use super::script::Script;

const MB: u64 = 1_000_000;

/// `models.state` with the first models `ready`, the next one `next` with
/// `bytes` on disk, the others waiting.
fn state(
    phase: InstallPhase,
    ready: usize,
    next: Option<(ModelItemStatus, u64)>,
    remaining_ms: Option<u64>,
) -> Event {
    let mut status = vec![(ModelItemStatus::Ready, 0); ready];
    status.extend(next);
    status.resize(NEEDED.len(), (ModelItemStatus::Waiting, 0));
    let mut install = install(phase, &status);
    install.remaining_ms = remaining_ms;
    Event::ModelsState { install }
}

/// Each step of the first start, a second or a state change apart.
#[must_use]
pub fn first_start() -> Vec<EventEnvelope> {
    use InstallPhase::{Checking, Failed, Paused, Ready, Running};
    use ModelItemStatus::{Downloading, Waiting};
    let failed = || {
        Some((
            ModelItemStatus::Failed {
                reason: "no byte received for 60 s from https://huggingface.co".to_owned(),
            },
            160 * MB,
        ))
    };
    let steps = [
        (0, state(Checking, 0, None, None)),
        (300, state(Running, 0, Some((Downloading, 0)), None)),
        (700, state(Running, 1, Some((Downloading, 0)), None)),
        (
            1_000,
            state(Running, 1, Some((Downloading, 40 * MB)), Some(23_000)),
        ),
        (
            1_000,
            state(Running, 1, Some((Downloading, 85 * MB)), Some(21_000)),
        ),
        (400, state(Paused, 1, Some((Waiting, 85 * MB)), None)),
        (3_000, state(Running, 1, Some((Downloading, 85 * MB)), None)),
        (
            1_000,
            state(Running, 1, Some((Downloading, 130 * MB)), Some(20_000)),
        ),
        (1_000, state(Running, 1, failed(), None)),
        (0, state(Failed, 1, failed(), None)),
        (
            2_500,
            state(Running, 1, Some((Downloading, 160 * MB)), None),
        ),
        (
            1_000,
            state(Running, 2, Some((Downloading, 30 * MB)), Some(9_000)),
        ),
        (
            1_000,
            state(Running, 3, Some((Downloading, 120 * MB)), Some(4_000)),
        ),
        (1_000, state(Ready, 6, None, None)),
    ];
    let mut script = Script::new(None);
    for (ms, event) in steps {
        script = script.after(ms, event);
    }
    script.done()
}

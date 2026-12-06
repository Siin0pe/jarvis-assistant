//! Fakes of the voice loader, the voice models and the thread priority,
//! for the tests of this module: they record what they saw, so a test reads
//! which voice loaded, on which thread, and which one spoke.

use std::sync::Arc;

use parking_lot::Mutex;

use super::ports::{VoiceLoader, VoiceModel};
use crate::priority::{Priority, PriorityError, Raised, ThreadPriority};
use crate::tts::ports::{Speech, TtsError};
use crate::tts::voices::{CatalogVoice, VoiceSetupError};

/// What the fakes saw: voices loaded and dropped, sentences spoken
/// (warm-ups included), and the thread each load ran on.
#[derive(Debug, Default)]
pub(super) struct Seen {
    pub(super) loads: Vec<(String, Option<String>)>,
    pub(super) drops: Vec<String>,
    pub(super) spoken: Vec<String>,
    pub(super) raised_on: Vec<Option<String>>,
}

pub(super) type Shared = Arc<Mutex<Seen>>;

pub(super) fn thread_name() -> Option<String> {
    std::thread::current().name().map(str::to_owned)
}

/// Answers with one sample, its voice's speaker id, so a test knows
/// which voice spoke.
pub(super) struct FakeModel {
    id: String,
    sample: f32,
    pub(super) seen: Shared,
    fail: bool,
}

impl VoiceModel for FakeModel {
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError> {
        self.seen.lock().spoken.push(text.to_owned());
        if self.fail {
            return Err(TtsError::Synthesis("broken".to_owned()));
        }
        Ok(Speech {
            samples: vec![self.sample],
            sample_rate: 16_000,
        })
    }
}

impl Drop for FakeModel {
    fn drop(&mut self) {
        self.seen.lock().drops.push(self.id.clone());
    }
}

/// Loads fake models; `missing` fails to load, `broken` to speak.
#[derive(Default)]
pub(super) struct FakeLoader {
    pub(super) seen: Shared,
    pub(super) missing: Option<&'static str>,
    pub(super) broken: Option<&'static str>,
}

impl VoiceLoader for FakeLoader {
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        self.seen
            .lock()
            .loads
            .push((voice.id.clone(), thread_name()));
        if self.missing == Some(voice.id.as_str()) {
            return Err(VoiceSetupError::MissingFile(voice.dir.clone()));
        }
        Ok(Box::new(FakeModel {
            id: voice.id.clone(),
            sample: f32::from(u8::try_from(voice.speaker).unwrap()),
            seen: Arc::clone(&self.seen),
            fail: self.broken == Some(voice.id.as_str()),
        }))
    }
}

#[derive(Debug)]
pub(super) struct FakePriority(pub(super) Shared);

impl ThreadPriority for FakePriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        self.0.lock().raised_on.push(thread_name());
        Ok(Raised {
            before: Priority::Nice(0),
            after: Priority::Nice(-10),
        })
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        Ok(Priority::Nice(0))
    }
}

//! The settings' voices (JAR-171): `voice.list`, the voices `models.lock`
//! lists as the voice chain reads them, and `voice.test`, a short sentence
//! said with the voice chosen for a language.
//!
//! The test sentence is spoken under an id of its own, never a turn's: a
//! turn's id would make its `tts.started` count as that turn's first word
//! heard (ENF-01), and a « stop » that cut the turn keeps its id silent. It
//! is refused while a turn runs, and stops nothing: it waits behind what
//! the voice is saying, so the end of an answer is never cut. Nor is it an
//! answer: its speech neither pauses nor opens the listening timers (no
//! follow-up window after it), which the orchestrator tells by its id.

use std::collections::BTreeMap;

use jarvis_protocol::{CommandError, CommandOutcome, Lang, TurnId};
use uuid::Uuid;

use super::Orchestrator;
use super::running::Running;
use super::voice_replies::{Refusal, sample};

impl Orchestrator {
    /// `voice.list`: the voices, or why the voice chain cannot read them.
    pub(super) async fn list_voices(&self) -> CommandOutcome {
        match self.voice.voices().await {
            Ok(voices) => CommandOutcome::Voices { voices },
            Err(error) => {
                tracing::warn!(%error, "cannot list the voices");
                self.refuse(Refusal::Unreadable)
            }
        }
    }

    /// `voice.test`: says [`sample`] in `lang`, with the voice the settings
    /// chose for it. Said with the voice cut too (`voiceOutput` false): the
    /// user asked to hear it, and the setting cuts the answers, not this.
    ///
    /// The running turn's lock is held from the check to the queued
    /// sentence, so no turn starts between them and waits behind the test;
    /// `speak` never waits (it queues), so nothing is held across a wait.
    pub(super) async fn test_voice(&self, lang: Lang) -> CommandOutcome {
        let running = self.running.lock().await;
        if running.as_ref().is_some_and(Running::is_live) {
            return self.refuse(Refusal::StillAnswering);
        }
        let speech_id = TurnId::new(Uuid::now_v7().to_string());
        // Known before the voice can report it.
        self.shared.lock().samples.add(speech_id.clone());
        let spoken = self
            .voice
            .speak(sample(lang).to_owned(), speech_id.clone(), lang)
            .await;
        drop(running);
        if let Err(error) = spoken {
            let _forgotten: bool = self.shared.lock().samples.remove(&speech_id);
            tracing::warn!(%error, ?lang, "the voice test cannot be said");
            return self.refuse(Refusal::CannotSpeak);
        }
        // One sentence: the voice may end it, and send `tts.ended`.
        self.voice.end_turn(speech_id).await;
        CommandOutcome::Accepted
    }

    /// Checks a `settings.update` that changes `voices`: each voice chosen
    /// anew is one the voice chain lists for its language, installed. The
    /// voice would refuse it anyway, but only after the settings applied and
    /// were recorded, and an unknown or other language's voice in
    /// `config.toml` keeps every voice from starting at the next launch.
    pub(super) async fn check_voices(
        &self,
        current: &BTreeMap<Lang, String>,
        wanted: &BTreeMap<Lang, String>,
    ) -> Result<(), CommandError> {
        let listed = self.voice.voices().await.map_err(|error| {
            tracing::warn!(%error, "cannot list the voices to check a choice");
            Refusal::Unreadable.error(self.shared.lock().config.settings.language)
        })?;
        for (lang, id) in wanted {
            if current.get(lang) == Some(id) {
                continue;
            }
            match listed.iter().find(|voice| voice.id == *id) {
                Some(voice) if voice.lang == *lang && voice.installed => {}
                Some(voice) if voice.lang == *lang => {
                    return Err(CommandError::InvalidArgument {
                        reason: format!("voice {id} is not downloaded"),
                    });
                }
                _ => {
                    return Err(CommandError::InvalidArgument {
                        reason: format!("no voice {id} for {lang:?}"),
                    });
                }
            }
        }
        Ok(())
    }

    /// Refuses a voice command with `refusal`'s text, in the settings'
    /// language: the voice's own error, technical, goes to the log only.
    fn refuse(&self, refusal: Refusal) -> CommandOutcome {
        CommandOutcome::Rejected {
            error: refusal.error(self.shared.lock().config.settings.language),
        }
    }
}

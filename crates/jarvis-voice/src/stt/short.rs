//! A short word said alone, recovered when the stream gave no text for it
//! (JAR-98).
//!
//! A word of one syllable said alone, « oui », « non » or « stop », often
//! comes out of the streaming model with no text: too little audio for its
//! chunk (Nemotron gave text for 4 of the 47 clips of JAR-98). While Jarvis
//! speaks or waits for an answer, the [`Endpointer`](super::Endpointer)
//! keeps the last seconds of audio in a [`ShortTake`]; when speech ends
//! with no text, the take is transcribed on its own
//! ([`SttEngine::transcribe_short`]) and read as a [`ShortAnswer`], which
//! counts as the rule says ([`ShortAnswer::counts`]). Ported from Kobi
//! (`kobi-app/src/ecoute.rs`, `Rattrapage`, KOB-197 and KOB-248).

use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{SttEngine, SttError, Transcript};
use crate::answer::{JarvisVoice, ShortAnswer};
use crate::vad::{SAMPLE_RATE, samples_in};

/// The last audio kept for a take: a short word, its margins and the
/// detector's 500 ms of silence after it fit (Kobi's `RATTRAPAGE_MAX`).
pub const SHORT_TAKE_KEPT: Duration = Duration::from_secs(3);

/// How long the loud part of a take lasts when it is a short word (Kobi's
/// `MOT_COURT`): shorter is a click, longer is no short word.
pub const SHORT_WORD: RangeInclusive<Duration> =
    Duration::from_millis(100)..=Duration::from_millis(1_500);

/// Amplitude, linear, above which a sample belongs to the word: about
/// -34 dBFS (Kobi's `mot_court`). The silence around the word is cut, so
/// the model hears the word and not the detector's margins.
const LOUD: f32 = 0.02;

/// Audio kept on each side of the loud part: its soft start and end (the
/// « s » of « stop », a nasal « n »). Cut at the loud part, as Kobi did,
/// Nemotron gave no text for most French words of the clips of JAR-98;
/// with 100 ms it heard 21 Supertonic clips of 24 instead of 8.
const MARGIN: Duration = Duration::from_millis(100);

/// The last audio of the take of speech under way, and whether the stream
/// gave any text for it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShortTake {
    /// The last [`SHORT_TAKE_KEPT`] of audio at most.
    audio: VecDeque<f32>,
    text_heard: bool,
}

impl ShortTake {
    /// An empty take.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Speech starts: forgets the previous take.
    pub fn start(&mut self) {
        self.audio.clear();
        self.text_heard = false;
    }

    /// Keeps `samples`, given to the stream too: the last
    /// [`SHORT_TAKE_KEPT`] of them.
    pub fn push(&mut self, samples: &[f32]) {
        let kept = samples_in(SHORT_TAKE_KEPT, SAMPLE_RATE).unwrap_or(0);
        let samples = &samples[samples.len().saturating_sub(kept)..];
        let overflow = (self.audio.len() + samples.len()).saturating_sub(kept);
        self.audio.drain(..overflow);
        self.audio.extend(samples);
    }

    /// Notes the transcripts the stream gave for this take: one with text
    /// means the take needs no recovery.
    pub fn heard(&mut self, transcripts: &[Transcript]) {
        self.text_heard |= transcripts.iter().any(|t| !t.text.trim().is_empty());
    }

    /// Speech ended: when the stream gave no text and the take's loud part
    /// lasts as a short word, transcribes it on its own and returns the
    /// short answer it says, if that answer counts while the voice is as
    /// `voice` says. `lang` is the user's language: the model hears the take
    /// in it, and reads the text in it when it names none. Forgets the take.
    ///
    /// Call it only while Jarvis speaks or waits for an answer (the card,
    /// the follow-up window): elsewhere a short word is not an answer.
    ///
    /// # Errors
    ///
    /// When the engine fails.
    pub fn recover(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        voice: JarvisVoice,
        lang: Lang,
    ) -> Result<Option<ShortAnswer>, SttError> {
        let mut audio = std::mem::take(&mut self.audio);
        let text_heard = std::mem::take(&mut self.text_heard);
        let Some(word) = short_word(audio.make_contiguous()).filter(|_| !text_heard) else {
            return Ok(None);
        };
        let Some(transcript) = engine.transcribe_short(word, lang)? else {
            return Ok(None);
        };
        Ok(
            ShortAnswer::read(&transcript.text, transcript.lang.unwrap_or(lang))
                .filter(|answer| answer.counts(voice)),
        )
    }
}

/// The loud part of `audio` with [`MARGIN`] on each side, when the loud
/// part lasts as a short word.
fn short_word(audio: &[f32]) -> Option<&[f32]> {
    let loud = |x: &f32| x.abs() > LOUD;
    let start = audio.iter().position(loud)?;
    let end = audio.iter().rposition(loud)? + 1;
    let shortest = samples_in(*SHORT_WORD.start(), SAMPLE_RATE)?;
    let longest = samples_in(*SHORT_WORD.end(), SAMPLE_RATE)?;
    let margin = samples_in(MARGIN, SAMPLE_RATE)?;
    (shortest..=longest)
        .contains(&(end - start))
        .then(|| &audio[start.saturating_sub(margin)..(end + margin).min(audio.len())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt::ScriptedStt;

    const MS: usize = SAMPLE_RATE as usize / 1_000;

    /// `ms` of a loud tone between 200 ms of silence on each side.
    fn take(ms: usize) -> Vec<f32> {
        let mut audio = vec![0.0; 200 * MS];
        audio.extend((0..ms * MS).map(|i| if i % 2 == 0 { 0.3 } else { -0.3 }));
        audio.extend(vec![0.0; 200 * MS]);
        audio
    }

    fn engine(heard: &[&str]) -> ScriptedStt {
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(100),
            Duration::from_millis(100),
        )
        .hearing_short(heard)
    }

    fn recover(engine: &mut ScriptedStt, audio: &[f32], voice: JarvisVoice) -> Option<ShortAnswer> {
        let mut short = ShortTake::new();
        short.start();
        short.push(audio);
        short.recover(engine, voice, Lang::Fr).unwrap()
    }

    #[test]
    fn a_short_take_without_text_is_transcribed_alone_with_little_silence() {
        let mut stt = engine(&["Oui."]);
        assert_eq!(
            recover(&mut stt, &take(300), JarvisVoice::Finished),
            Some(ShortAnswer::Yes)
        );
        // The loud part and 100 ms on each side: 500 ms of the take's 700.
        assert_eq!(stt.short_takes(), [500 * MS]);
    }

    #[test]
    fn while_jarvis_speaks_only_stop_is_recovered() {
        let mut stt = engine(&["Ouais", "Stop !"]);
        assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Speaking), None);
        assert_eq!(
            recover(&mut stt, &take(300), JarvisVoice::Speaking),
            Some(ShortAnswer::Stop)
        );
    }

    #[test]
    fn a_take_the_stream_gave_text_for_is_left_alone() {
        let mut stt = engine(&["Non"]);
        let mut short = ShortTake::new();
        short.start();
        short.push(&take(300));
        short.heard(&[Transcript {
            text: "non".to_owned(),
            is_final: false,
            lang: None,
        }]);
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Finished, Lang::Fr)
                .unwrap(),
            None
        );
        assert_eq!(stt.short_takes(), [0_usize; 0]);
        // The next take starts afresh: the text heard belonged to the last.
        short.start();
        short.push(&take(300));
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Finished, Lang::Fr)
                .unwrap(),
            Some(ShortAnswer::No)
        );
    }

    #[test]
    fn a_click_a_long_take_or_silence_is_not_transcribed() {
        let mut stt = engine(&["oui", "oui", "oui"]);
        for audio in [take(50), take(1_600), vec![0.0; 500 * MS]] {
            assert_eq!(recover(&mut stt, &audio, JarvisVoice::Finished), None);
        }
        assert_eq!(stt.short_takes(), [0_usize; 0]);
    }

    #[test]
    fn words_that_are_no_short_answer_or_no_word_give_nothing() {
        let mut stt = engine(&["Mets un minuteur", ""]);
        assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Finished), None);
        assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Finished), None);
        assert_eq!(stt.short_takes().len(), 2);
    }

    #[test]
    fn only_the_last_seconds_are_kept() {
        let mut short = ShortTake::new();
        // A long noise, then a short word: only the word is left in the
        // last 3 s, so it is recovered.
        short.push(&take(2_000));
        short.push(&vec![0.0; 3_000 * MS]);
        short.push(&take(300));
        assert_eq!(short.audio.len(), 3_000 * MS);
        let mut stt = engine(&["stop"]);
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Speaking, Lang::Fr)
                .unwrap(),
            Some(ShortAnswer::Stop)
        );
    }
}

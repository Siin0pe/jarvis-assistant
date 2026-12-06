//! A short word said alone, recovered when the stream gave no text for it
//! (JAR-98).
//!
//! A word of one syllable said alone, « oui », « non » or « stop », often
//! comes out of the streaming model with no text: too little audio for its
//! chunk (Nemotron gave text for 4 of the 47 clips of JAR-98). While Jarvis
//! speaks or waits for an answer, the [`Endpointer`](super::Endpointer)
//! keeps the last seconds of audio in a [`ShortTake`]; when speech ended
//! with no text, the speech is transcribed on its own
//! ([`SttEngine::transcribe_short`]) and read as a [`ShortAnswer`], which
//! counts as the rule says ([`ShortAnswer::counts`]). Ported from Kobi
//! (`kobi-app/src/ecoute.rs`, `Rattrapage`, KOB-197 and KOB-248).

use std::collections::VecDeque;
use std::ops::{Range, RangeInclusive};
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{SttEngine, SttError};
use crate::answer::{JarvisVoice, ShortAnswer};
use crate::vad::{SAMPLE_RATE, samples_in};

/// The last audio kept: a short word, its margins and the wait for the end
/// of an utterance after it (1.05 s) fit (Kobi's `RATTRAPAGE_MAX`).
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

/// The last [`SHORT_TAKE_KEPT`] of the audio given to the stream, with
/// their positions, to transcribe a short speech again on its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShortTake {
    /// The last samples, [`SHORT_TAKE_KEPT`] at most.
    audio: VecDeque<f32>,
    /// Position after the last sample kept.
    end: u64,
}

impl ShortTake {
    /// An empty take.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the audio kept.
    pub fn clear(&mut self) {
        self.audio.clear();
    }

    /// Keeps `samples`, given to the stream too, whose last one ends at
    /// position `end`. Audio that does not follow the audio kept (a gap,
    /// after a silence the stream was not fed) replaces it.
    pub fn push(&mut self, samples: &[f32], end: u64) {
        let start = end.saturating_sub(samples.len() as u64);
        if start != self.end {
            self.audio.clear();
        }
        self.end = end;
        let kept = samples_in(SHORT_TAKE_KEPT, SAMPLE_RATE).unwrap_or(0);
        let samples = &samples[samples.len().saturating_sub(kept)..];
        let overflow = (self.audio.len() + samples.len()).saturating_sub(kept);
        self.audio.drain(..overflow);
        self.audio.extend(samples);
    }

    /// Transcribes the speech between the positions `speech` on its own,
    /// when its loud part lasts as a short word, and returns the short
    /// answer it says, if that answer counts while the voice is as `voice`
    /// says. `lang` is the user's language: the model hears the speech in
    /// it, and reads the text in it when it names none. Only the speech is
    /// read, so sound before it (Jarvis's echo) cannot make it look long.
    ///
    /// Call it for speech the stream gave no text for, only while Jarvis
    /// speaks or waits for an answer (the card, the follow-up window):
    /// elsewhere a short word is not an answer.
    ///
    /// # Errors
    ///
    /// When the engine fails.
    pub fn recover(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        voice: JarvisVoice,
        lang: Lang,
        speech: Range<u64>,
    ) -> Result<Option<ShortAnswer>, SttError> {
        let margin = samples_in(MARGIN, SAMPLE_RATE).unwrap_or(0) as u64;
        let first = self.end.saturating_sub(self.audio.len() as u64);
        let index = |position: u64| {
            usize::try_from(position.clamp(first, self.end) - first).unwrap_or(usize::MAX)
        };
        let from = index(speech.start.saturating_sub(margin));
        let to = index(speech.end.saturating_add(margin));
        let audio = self.audio.make_contiguous();
        let Some(word) = audio.get(from..to).and_then(short_word) else {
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

    fn tone(ms: usize) -> impl Iterator<Item = f32> {
        (0..ms * MS).map(|i| if i % 2 == 0 { 0.3 } else { -0.3 })
    }

    /// `ms` of a loud tone between 200 ms of silence on each side.
    fn take(ms: usize) -> Vec<f32> {
        let mut audio = vec![0.0; 200 * MS];
        audio.extend(tone(ms));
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

    fn position(ms: usize) -> u64 {
        (ms * MS) as u64
    }

    /// `audio` alone in a take, all of it speech.
    fn recover(engine: &mut ScriptedStt, audio: &[f32], voice: JarvisVoice) -> Option<ShortAnswer> {
        let mut short = ShortTake::new();
        short.push(audio, audio.len() as u64);
        short
            .recover(engine, voice, Lang::Fr, 0..audio.len() as u64)
            .unwrap()
    }

    #[test]
    fn a_short_take_is_transcribed_alone_with_little_silence() {
        let mut stt = engine(&["Oui."]);
        assert_eq!(
            recover(&mut stt, &take(300), JarvisVoice::Finished),
            Some(ShortAnswer::Yes)
        );
        // The loud part and 100 ms on each side: 500 ms of the take's 700.
        assert_eq!(stt.short_takes(), [500 * MS]);
        assert_eq!(stt.short_langs(), [Lang::Fr]);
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
    fn only_the_speech_is_read_not_the_sound_before_it() {
        // Jarvis's echo, loud, until 1.5 s; silence; « stop » from 2 s to
        // 2.3 s, which the detector placed there.
        let mut audio: Vec<f32> = tone(1_500).collect();
        audio.extend(vec![0.0; 500 * MS]);
        audio.extend(tone(300));
        audio.extend(vec![0.0; 500 * MS]);
        let mut short = ShortTake::new();
        // In two blocks, as the listening thread reads them.
        let half = audio.len() / 2;
        short.push(&audio[..half], half as u64);
        short.push(&audio[half..], audio.len() as u64);
        let mut stt = engine(&["stop", "stop"]);
        let speech = position(2_000)..position(2_300);
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Speaking, Lang::Fr, speech)
                .unwrap(),
            Some(ShortAnswer::Stop)
        );
        assert_eq!(stt.short_takes(), [500 * MS]);
        // The whole audio as speech: its loud part is too long.
        let all = 0..audio.len() as u64;
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Speaking, Lang::Fr, all)
                .unwrap(),
            None
        );
    }

    #[test]
    fn only_the_last_seconds_are_kept_and_a_gap_starts_afresh() {
        let mut short = ShortTake::new();
        short.push(&vec![0.0; 4_000 * MS], position(4_000));
        assert_eq!(short.audio.len(), 3_000 * MS);
        // Audio from after a gap replaces what was kept.
        short.push(&take(300), position(10_000));
        assert_eq!(short.audio.len(), 700 * MS);
        let mut stt = engine(&["non"]);
        let speech = position(9_300)..position(10_000);
        assert_eq!(
            short
                .recover(&mut stt, JarvisVoice::Finished, Lang::Fr, speech)
                .unwrap(),
            Some(ShortAnswer::No)
        );
        // Speech that is no longer kept gives nothing.
        assert_eq!(
            short
                .recover(
                    &mut stt,
                    JarvisVoice::Finished,
                    Lang::Fr,
                    0..position(1_000)
                )
                .unwrap(),
            None
        );
    }
}

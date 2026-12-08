//! A short word said alone, recovered when the stream gave no text for it
//! (JAR-98).
//!
//! A word of one syllable said alone, « oui », « non » or « stop », often
//! comes out of the streaming model with no text: too little audio for its
//! chunk (Nemotron gave text for 4 of the 47 clips of JAR-98). While Jarvis
//! speaks or waits for an answer, the [`Endpointer`](super::Endpointer)
//! keeps the last seconds of audio in a [`ShortTake`]; when speech ended
//! with no text, the speech is transcribed on its own
//! ([`SttEngine::start_short`]) and read as a [`ShortAnswer`], which
//! counts as the rule says ([`short_answer`]). Ported from Kobi
//! (`kobi-app/src/ecoute.rs`, `Rattrapage`, KOB-197 and KOB-248).

use std::collections::VecDeque;
use std::ops::{Range, RangeInclusive};
use std::time::Duration;

use jarvis_protocol::Lang;

use super::ports::{ShortStep, SttEngine, SttError, Transcript};
use crate::answer::{JarvisVoice, ShortAnswer};
use crate::vad::{SAMPLE_RATE, samples_in};

/// The last audio kept: a short word, its margins and the wait for the end
/// of an utterance after it (1.05 s) fit (Kobi's `RATTRAPAGE_MAX`).
const SHORT_TAKE_KEPT: Duration = Duration::from_secs(3);

/// How long the loud part of a take lasts when it is a short word (Kobi's
/// `MOT_COURT`): shorter is a click, longer is no short word.
const SHORT_WORD: RangeInclusive<Duration> =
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

/// The last 3 s of the audio given to the stream, with
/// their positions, to transcribe a short speech again on its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShortTake {
    /// The last samples, [`SHORT_TAKE_KEPT`] at most.
    audio: VecDeque<f32>,
    /// Position after the last sample kept.
    end: u64,
}

impl ShortTake {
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

    /// The speech between the positions `speech`, cut to its loud part and
    /// 100 ms on each side, when that part lasts as a short word: the
    /// take to transcribe on its own ([`SttEngine::start_short`]). Only the
    /// speech is read, so sound before it (Jarvis's echo) cannot make it
    /// look long.
    ///
    /// Call it for speech the stream gave no text for, only while Jarvis
    /// speaks or waits for an answer (the card, the follow-up window):
    /// elsewhere a short word is not an answer.
    pub fn word(&mut self, speech: Range<u64>) -> Option<&[f32]> {
        let margin = margin_samples() as u64;
        let first = self.end.saturating_sub(self.audio.len() as u64);
        let index = |position: u64| {
            usize::try_from(position.clamp(first, self.end) - first).unwrap_or(usize::MAX)
        };
        let from = index(speech.start.saturating_sub(margin));
        let to = index(speech.end.saturating_add(margin));
        self.audio
            .make_contiguous()
            .get(from..to)
            .and_then(short_word)
    }
}

/// Pieces of a take decoded in the block that starts it while Jarvis speaks:
/// a short word's first try is 3 chunks of the model. His echo gives the
/// stream text a moment later, which ends the utterance and drops a take
/// still under way, and at a piece per block the « stop » came after the end
/// of the answer (JAR-165). The microphone's ring holds 4 s meanwhile: a
/// take longer than a short word, or a loaded machine, can pass that and
/// lose audio. A « oui » or « non » decoded while the voice ends is read as
/// said over it, and does not count.
const SPEAKING_PIECES: usize = 3;

/// The short answer `transcript` says, if that answer counts while the
/// voice is as `voice` says. `lang` is the user's language: the text is
/// read in it when the model names none.
fn short_answer(transcript: &Transcript, lang: Lang, voice: JarvisVoice) -> Option<ShortAnswer> {
    ShortAnswer::read(&transcript.text, transcript.lang.unwrap_or(lang))
        .filter(|answer| answer.counts(voice))
}

/// Short answers recovered while the voice is as it says: the last audio,
/// and the take being transcribed, a chunk per block of the stream, so the
/// listening thread never waits for it (JAR-126), but for the first ones
/// while Jarvis speaks ([`SPEAKING_PIECES`]).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ShortRecovery {
    voice: JarvisVoice,
    take: ShortTake,
    /// While a take is transcribed: where its speech ended.
    speech_end: Option<u64>,
}

/// A short answer recovered: what it says, and where its speech ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Recovered {
    pub(super) answer: ShortAnswer,
    /// The word its `voice.final` carries ([`ShortAnswer::word_heard`]).
    pub(super) word: &'static str,
    pub(super) speech_end: u64,
}

impl ShortRecovery {
    pub(super) fn new(voice: JarvisVoice) -> Self {
        Self {
            voice,
            take: ShortTake::default(),
            speech_end: None,
        }
    }

    /// The voice a take is read with once it is over, even when it changed
    /// while the take was transcribed.
    pub(super) const fn set_voice(&mut self, voice: JarvisVoice) {
        self.voice = voice;
    }

    /// Pieces to decode in the block that starts a take: one as the
    /// stream's own (JAR-126), or [`SPEAKING_PIECES`] while Jarvis speaks.
    pub(super) const fn pieces_at_start(&self) -> usize {
        match self.voice {
            JarvisVoice::Speaking => SPEAKING_PIECES,
            JarvisVoice::Finished => 1,
        }
    }

    /// Keeps `samples`, given to the stream too: see [`ShortTake::push`].
    pub(super) fn push(&mut self, samples: &[f32], end: u64) {
        self.take.push(samples, end);
    }

    /// Forgets the audio kept and the take under way, when the engine
    /// dropped it too ([`SttEngine::reset`]).
    pub(super) fn clear(&mut self) {
        self.take.clear();
        self.speech_end = None;
    }

    /// Whether a take is being transcribed.
    pub(super) const fn under_way(&self) -> bool {
        self.speech_end.is_some()
    }

    /// Starts transcribing the speech between the positions `speech` on
    /// its own, in the user's language `lang`, when it lasts as a short
    /// word ([`ShortTake::word`]).
    pub(super) fn start(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        speech: Range<u64>,
        lang: Lang,
    ) {
        let end = speech.end;
        if let Some(word) = self.take.word(speech) {
            engine.start_short(word, lang);
            self.speech_end = Some(end);
        }
    }

    /// Drops the take under way, if any.
    pub(super) fn cancel(&mut self, engine: &mut (impl SttEngine + ?Sized)) {
        if self.speech_end.take().is_some() {
            engine.cancel_short();
        }
    }

    /// Decodes one more chunk of the take under way ([`SttEngine::step_short`]),
    /// and reads its text in `lang` once it is over: the answer it says, if
    /// one counts. `None` while it goes on, or with no take under way.
    ///
    /// # Errors
    ///
    /// When the engine fails; the take is then dropped.
    pub(super) fn step(
        &mut self,
        engine: &mut (impl SttEngine + ?Sized),
        lang: Lang,
    ) -> Result<Option<Recovered>, SttError> {
        let Some(speech_end) = self.speech_end else {
            return Ok(None);
        };
        let heard = match engine.step_short() {
            Ok(ShortStep::Pending) => return Ok(None),
            Ok(ShortStep::Done(heard)) => heard,
            Err(error) => {
                self.speech_end = None;
                return Err(error);
            }
        };
        self.speech_end = None;
        Ok(heard.and_then(|heard| {
            let answer = short_answer(&heard, lang, self.voice)?;
            let word = answer.word_heard(&heard.text, heard.lang.unwrap_or(lang));
            Some(Recovered {
                answer,
                word,
                speech_end,
            })
        }))
    }
}

/// [`MARGIN`] in samples.
fn margin_samples() -> usize {
    samples_in(MARGIN, SAMPLE_RATE).unwrap_or(0)
}

/// The loud part of `audio` with [`MARGIN`] on each side, when the loud
/// part lasts as a short word.
fn short_word(audio: &[f32]) -> Option<&[f32]> {
    let loud = |x: &f32| x.abs() > LOUD;
    let start = audio.iter().position(loud)?;
    let end = audio.iter().rposition(loud)? + 1;
    let shortest = samples_in(*SHORT_WORD.start(), SAMPLE_RATE)?;
    let longest = samples_in(*SHORT_WORD.end(), SAMPLE_RATE)?;
    let margin = margin_samples();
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

    /// The answer the speech `speech` of `short` says, transcribed to its
    /// end, in French.
    fn recover_in(
        short: &mut ShortTake,
        engine: &mut ScriptedStt,
        voice: JarvisVoice,
        speech: Range<u64>,
    ) -> Option<ShortAnswer> {
        engine.start_short(short.word(speech)?, Lang::Fr);
        loop {
            if let ShortStep::Done(heard) = engine.step_short().unwrap() {
                return heard.and_then(|heard| short_answer(&heard, Lang::Fr, voice));
            }
        }
    }

    /// `audio` alone in a take, all of it speech.
    fn recover(engine: &mut ScriptedStt, audio: &[f32], voice: JarvisVoice) -> Option<ShortAnswer> {
        let mut short = ShortTake::default();
        short.push(audio, audio.len() as u64);
        recover_in(&mut short, engine, voice, 0..audio.len() as u64)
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
        let mut short = ShortTake::default();
        // In two blocks, as the listening thread reads them.
        let half = audio.len() / 2;
        short.push(&audio[..half], half as u64);
        short.push(&audio[half..], audio.len() as u64);
        let mut stt = engine(&["stop", "stop"]);
        let speech = position(2_000)..position(2_300);
        assert_eq!(
            recover_in(&mut short, &mut stt, JarvisVoice::Speaking, speech),
            Some(ShortAnswer::Stop)
        );
        assert_eq!(stt.short_takes(), [500 * MS]);
        // The whole audio as speech: its loud part is too long.
        let all = 0..audio.len() as u64;
        assert_eq!(
            recover_in(&mut short, &mut stt, JarvisVoice::Speaking, all),
            None
        );
    }

    #[test]
    fn only_the_last_seconds_are_kept_and_a_gap_starts_afresh() {
        let mut short = ShortTake::default();
        short.push(&vec![0.0; 4_000 * MS], position(4_000));
        assert_eq!(short.audio.len(), 3_000 * MS);
        // Audio from after a gap replaces what was kept.
        short.push(&take(300), position(10_000));
        assert_eq!(short.audio.len(), 700 * MS);
        let mut stt = engine(&["non"]);
        let speech = position(9_300)..position(10_000);
        assert_eq!(
            recover_in(&mut short, &mut stt, JarvisVoice::Finished, speech),
            Some(ShortAnswer::No)
        );
        // Speech that is no longer kept gives nothing.
        assert_eq!(
            recover_in(
                &mut short,
                &mut stt,
                JarvisVoice::Finished,
                0..position(1_000)
            ),
            None
        );
    }

    #[test]
    fn a_recovery_steps_until_its_take_is_over_and_reads_it_then() {
        let mut stt = engine(&["stop"]).holding_short(2);
        let mut recovery = ShortRecovery::new(JarvisVoice::Speaking);
        let audio = take(300);
        recovery.push(&audio, audio.len() as u64);
        assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
        recovery.start(&mut stt, 0..position(700), Lang::Fr);
        assert!(recovery.under_way());
        for _ in 0..2 {
            assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
        }
        assert_eq!(
            recovery.step(&mut stt, Lang::Fr).unwrap(),
            Some(Recovered {
                answer: ShortAnswer::Stop,
                word: "stop",
                speech_end: position(700),
            })
        );
        assert!(!recovery.under_way());
        assert_eq!(stt.short_steps(), 3);
    }

    #[test]
    fn a_failed_or_cancelled_take_is_no_longer_under_way() {
        let mut stt = engine(&[]).failing_short();
        let mut recovery = ShortRecovery::new(JarvisVoice::Finished);
        let audio = take(300);
        recovery.push(&audio, audio.len() as u64);
        recovery.start(&mut stt, 0..position(700), Lang::Fr);
        assert!(recovery.step(&mut stt, Lang::Fr).is_err());
        assert!(!recovery.under_way());
        let mut stt = engine(&["oui"]).holding_short(5);
        recovery.start(&mut stt, 0..position(700), Lang::Fr);
        recovery.cancel(&mut stt);
        assert!(!recovery.under_way());
        // The engine dropped it too: a step gives nothing.
        assert_eq!(stt.step_short().unwrap(), crate::stt::ShortStep::Done(None));
    }

    #[test]
    fn a_take_is_read_with_the_voice_it_started_with() {
        // Started while Jarvis spoke, which would refuse « oui »; the voice
        // finished before the take was read, which counts.
        let mut stt = engine(&["Oui."]).holding_short(1);
        let mut recovery = ShortRecovery::new(JarvisVoice::Speaking);
        let audio = take(300);
        recovery.push(&audio, audio.len() as u64);
        recovery.start(&mut stt, 0..position(700), Lang::Fr);
        recovery.set_voice(JarvisVoice::Finished);
        assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
        assert_eq!(
            recovery.step(&mut stt, Lang::Fr).unwrap(),
            Some(Recovered {
                answer: ShortAnswer::Yes,
                word: "oui",
                speech_end: position(700),
            })
        );
    }

    #[test]
    fn clearing_the_take_drops_the_audio_kept() {
        let mut short = ShortTake::default();
        short.push(&take(300), position(700));
        assert!(short.word(0..position(700)).is_some());
        short.clear();
        assert!(short.word(0..position(700)).is_none());
    }

    #[test]
    fn a_speech_range_past_the_kept_audio_stops_at_the_take_s_end() {
        let mut short = ShortTake::default();
        short.push(&take(300), position(700));
        // The detector's end reaches far past what the take kept.
        let word = short.word(0..position(3_000)).expect("the loud part");
        assert_eq!(word.len(), 500 * MS);
    }
}

//! The audio of the utterance under way, kept for the second pass of the
//! medium and heavy recognition models (ADR-0100): once the stream ends a
//! request, the second pass transcribes that audio again, and its text is
//! the request (ADR-0211). The stream's text stands for a stop, obeyed
//! without waiting; for an utterance past [`SECOND_PASS_LONGEST`], whose
//! second pass would hold the listening thread too long; for one that began
//! on Jarvis's echo, whose words after the echo only the stream's text tells
//! apart; and when the second pass hears no word.

use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::stop_words::{HESITATIONS, STOP};

use crate::echo::words;
use crate::stt::{Endpointer, SttEngine};
use crate::vad::{SAMPLE_RATE, samples_in};
use crate::wake::keys;

/// The longest utterance the second pass transcribes again: Canary takes
/// about 1.2 s for it with two threads on a Ryzen 5 5500X3D, well within
/// the 4 s the microphone's ring holds meanwhile, with room for a slower
/// processor ([stt-models.md]).
///
/// [stt-models.md]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/research/stt-models.md
pub(super) const SECOND_PASS_LONGEST: Duration = Duration::from_secs(8);

/// Whether `text` is nothing but « stop » and Jarvis's name, one stop at
/// least, hesitations aside: « Jarvis, euh, stop ».
fn only_stops(text: &str) -> bool {
    let mut said = keys(text);
    said.retain(|word| !HESITATIONS.contains(&word.as_str()));
    said.iter().any(|word| word == STOP)
        && said.iter().all(|word| word == STOP || is_spoken_name(word))
}

/// Whether `text` opens on « stop », Jarvis's name alone before it:
/// « Jarvis, stop le minuteur ».
#[must_use]
pub fn opens_on_stop(text: &str) -> bool {
    let said = keys(text);
    let name = said.iter().take_while(|word| is_spoken_name(word)).count();
    said.get(name).is_some_and(|word| word == STOP)
}

/// The audio fed to the recognizer since the utterance began.
#[derive(Debug)]
pub(super) struct Whole {
    audio: Vec<f32>,
    /// [`SECOND_PASS_LONGEST`] in samples.
    longest: usize,
    /// The utterance went past `longest`: its audio is dropped.
    over: bool,
}

impl Whole {
    pub(super) fn new() -> Self {
        let longest = samples_in(SECOND_PASS_LONGEST, SAMPLE_RATE).unwrap_or(usize::MAX);
        Self {
            audio: Vec::new(),
            longest,
            over: false,
        }
    }

    /// A new utterance begins.
    pub(super) fn clear(&mut self) {
        self.audio.clear();
        self.over = false;
    }

    /// `samples` were fed to the recognizer.
    pub(super) fn push(&mut self, samples: &[f32]) {
        if self.over {
            return;
        }
        if self.audio.len() + samples.len() > self.longest {
            self.over = true;
            self.audio.clear();
            return;
        }
        if self.audio.capacity() == 0 {
            self.audio.reserve_exact(self.longest);
        }
        self.audio.extend_from_slice(samples);
    }

    /// The request of the utterance whose stream text is `text`, in `lang`:
    /// the second pass's text, or `text` where it stands. `echo_words` of
    /// Jarvis's echo were taken out of it.
    pub(super) fn request(
        &self,
        endpointer: &mut Endpointer<Box<dyn SttEngine>>,
        text: &str,
        lang: Lang,
        echo_words: usize,
    ) -> String {
        if self.over || self.audio.is_empty() || echo_words > 0 || only_stops(text) {
            return text.to_owned();
        }
        endpointer
            .retranscribe(&self.audio)
            .filter(|again| !words(again, lang).is_empty())
            .unwrap_or_else(|| text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::Whole;

    #[test]
    fn audio_past_the_longest_utterance_is_dropped_until_the_next_one() {
        let mut whole = Whole::new();
        whole.push(&vec![0.1; whole.longest]);
        assert!(!whole.over);
        whole.push(&[0.1]);
        assert!(whole.over);
        assert_eq!(whole.audio.len(), 0);
        whole.push(&[0.1; 10]);
        assert_eq!(whole.audio.len(), 0);

        whole.clear();
        whole.push(&[0.1; 10]);
        assert_eq!(whole.audio.len(), 10);
    }
}

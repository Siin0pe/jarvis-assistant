//! The audio of the utterance under way, kept for the second pass of the
//! medium and heavy recognition models (ADR-0100): once the stream ends a
//! request, the second pass transcribes that audio again, and its text is
//! the request. A short answer keeps the stream's text, which is told the
//! user's language and which the short answers' rules read; so does a stop,
//! obeyed without waiting; so does an utterance past
//! [`SECOND_PASS_LONGEST`], whose second pass would hold the listening
//! thread too long, and one that began on Jarvis's echo, whose words after
//! the echo only the stream's text tells apart.

use std::sync::LazyLock;
use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::stop_words::{STOP_PHRASES, nothing_but, opens_on};

use crate::echo::words;
use crate::stt::{Endpointer, SttEngine};
use crate::vad::{SAMPLE_RATE, samples_in};
use crate::wake::Addressing;

/// The longest utterance the second pass transcribes again: Canary takes
/// about 1.2 s for it with two threads on a Ryzen 5 5500X3D, well within
/// the 4 s the microphone's ring holds meanwhile, with room for a slower
/// processor ([stt-models.md]).
///
/// [stt-models.md]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/research/stt-models.md
pub(super) const SECOND_PASS_LONGEST: Duration = Duration::from_secs(8);

/// The fewest words of the stream's text the second pass transcribes
/// again: « stop », « oui » or « non merci » keep the stream's.
pub(super) const SECOND_PASS_FEWEST_WORDS: usize = 3;

/// The words of each phrase of [`STOP_PHRASES`], split once.
static STOPS: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| {
    STOP_PHRASES
        .iter()
        .map(|(phrase, _)| Addressing::keys(phrase))
        .collect()
});

/// Whether `text` is nothing but phrases that stop Jarvis and his name, one
/// stop at least: « Jarvis, stop, tais-toi ».
fn only_stops(text: &str) -> bool {
    let said = Addressing::keys(text);
    !said.iter().all(|word| is_spoken_name(word)) && nothing_but(&said, &*STOPS)
}

/// Whether `text` opens on a phrase that stops Jarvis, his name alone
/// before it: « Jarvis, arrête le minuteur ».
#[must_use]
pub fn opens_on_stop(text: &str) -> bool {
    opens_on(&Addressing::keys(text), &*STOPS)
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

    /// The second pass's text for the utterance whose stream text is
    /// `text`, in `lang`; `None` when the stream's text stands. `echo_words`
    /// of Jarvis's echo were taken out of it.
    pub(super) fn again(
        &self,
        endpointer: &mut Endpointer<Box<dyn SttEngine>>,
        text: &str,
        lang: Lang,
        echo_words: usize,
    ) -> Option<String> {
        if self.over || self.audio.is_empty() || echo_words > 0 {
            return None;
        }
        if words(text, lang).len() < SECOND_PASS_FEWEST_WORDS || only_stops(text) {
            return None;
        }
        endpointer.retranscribe(&self.audio)
    }

    /// The request of a call whose stream text is `text` and whose request
    /// the stream read as `request`: the second pass's, when it reads a
    /// call with a request too, otherwise `request`. A request that is
    /// only a stop is not read again, whatever greets Jarvis before it.
    pub(super) fn request(
        &self,
        endpointer: &mut Endpointer<Box<dyn SttEngine>>,
        text: &str,
        lang: Lang,
        echo_words: usize,
        request: String,
    ) -> String {
        if only_stops(&request) {
            return request;
        }
        match self
            .again(endpointer, text, lang, echo_words)
            .map(|again| Addressing::read(&again))
        {
            Some(Addressing::Call { request: again }) if !again.is_empty() => again,
            _ => request,
        }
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

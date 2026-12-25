//! The stream and its second pass as one engine (ADR-0100): Nemotron's
//! stream does everything a [`SttEngine`] does, and the second pass's model
//! answers [`SttEngine::retranscribe`].

use jarvis_protocol::Lang;

use super::misheard::corrected;
use super::ports::{ShortStep, SttEngine, SttError, Transcript};

/// A model that transcribes a whole utterance at once.
pub trait Retranscriber {
    /// The text of `audio`, 16 kHz mono, in `lang`; `None` when no word
    /// was heard or the model failed.
    fn transcribe(&self, audio: &[f32], lang: Lang) -> Option<String>;
}

/// `stream`, with `second` transcribing each utterance again on request.
#[derive(Debug)]
pub struct TwoPass<E, R> {
    stream: E,
    second: R,
}

impl<E, R> TwoPass<E, R> {
    /// `stream` and its second pass `second`.
    pub const fn new(stream: E, second: R) -> Self {
        Self { stream, second }
    }
}

impl<E: SttEngine, R: Retranscriber> SttEngine for TwoPass<E, R> {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        self.stream.accept(samples)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        self.stream.finish()
    }

    fn reset(&mut self) {
        self.stream.reset();
    }

    fn set_language(&mut self, lang: Lang) {
        self.stream.set_language(lang);
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        self.stream.start_short(take, lang);
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        self.stream.step_short()
    }

    fn cancel_short(&mut self) {
        self.stream.cancel_short();
    }

    fn retranscribe(&mut self, audio: &[f32], lang: Lang) -> Option<String> {
        self.second.transcribe(audio, lang).map(corrected)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use super::*;
    use crate::stt::ScriptedStt;

    /// Answers with the samples' count, and records the language.
    #[derive(Default)]
    struct Counts(RefCell<Vec<Lang>>);

    impl Retranscriber for Counts {
        fn transcribe(&self, audio: &[f32], lang: Lang) -> Option<String> {
            self.0.borrow_mut().push(lang);
            Some(format!("{} samples", audio.len()))
        }
    }

    fn stream() -> ScriptedStt {
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(100),
            Duration::from_millis(800),
        )
    }

    #[test]
    fn the_second_pass_transcribes_the_utterance_again_in_the_language_given() {
        let mut engine = TwoPass::new(stream(), Counts::default());

        let again = engine.retranscribe(&[0.1; 320], Lang::En);

        assert_eq!(again.as_deref(), Some("320 samples"));
        assert_eq!(*engine.second.0.borrow(), [Lang::En]);
    }

    #[test]
    fn a_word_the_second_pass_mishears_is_put_right() {
        struct Heard;
        impl Retranscriber for Heard {
            fn transcribe(&self, _audio: &[f32], _lang: Lang) -> Option<String> {
                Some("Mets un miniteur.".to_owned())
            }
        }
        let again = TwoPass::new(stream(), Heard).retranscribe(&[0.1; 320], Lang::Fr);
        assert_eq!(again.as_deref(), Some("Mets un minuteur."));
    }

    #[test]
    fn an_engine_without_a_second_pass_leaves_the_stream_s_text() {
        assert_eq!(stream().retranscribe(&[0.1; 320], Lang::Fr), None);
    }
}

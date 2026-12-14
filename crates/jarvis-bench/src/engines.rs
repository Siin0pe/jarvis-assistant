//! Real engines under test, run by sherpa-onnx.
//!
//! - [`Streaming`]: a streaming transducer as the product runs it,
//!   [`jarvis_voice::StreamingTransducer`] (Nemotron 3.5 ASR Streaming,
//!   Zipformer).
//! - [`window::SlidingWindow`]: a model that only transcribes whole audio
//!   (Parakeet TDT, Canary), passed over the stream in a sliding window.

pub mod offline;
pub mod window;

use std::path::Path;

use jarvis_voice::{
    StreamingTransducer, SttEngine, Transcript, TransducerFiles, TransducerSettings,
};

use crate::metrics::normalize::Lang;
use crate::replay::{EngineError, EngineInfo, Hypothesis, Recognizer};

/// The sherpa-onnx library the engines run, for the report.
#[must_use]
pub fn sherpa_onnx_version() -> String {
    format!("sherpa-onnx {}", sherpa_onnx::version())
}

/// Name of a model, from its folder.
#[must_use]
pub fn model_name(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// A streaming transducer, through the product's adapter.
#[derive(Debug)]
pub struct Streaming {
    engine: StreamingTransducer,
    info: EngineInfo,
}

impl Streaming {
    /// Loads the transducer in `dir`.
    ///
    /// # Errors
    ///
    /// When a file is missing or sherpa-onnx refuses the model.
    pub fn open(dir: &Path, settings: &TransducerSettings) -> Result<Self, EngineError> {
        let failed = |e: jarvis_voice::SttError| EngineError(e.to_string());
        let files = TransducerFiles::in_dir(dir).map_err(failed)?;
        let engine = StreamingTransducer::open(&files, settings).map_err(failed)?;
        let lang = settings.language_option();
        let info = EngineInfo {
            name: "sherpa-onnx-online".into(),
            model: format!(
                "{}, end silence {} ms, replay {}/{} ms, language {lang}",
                model_name(dir),
                settings.end_silence.as_millis(),
                settings.replay_after_text.as_millis(),
                settings.replay_without_text.as_millis()
            ),
            version: sherpa_onnx_version(),
            threads: u32::from(settings.threads),
        };
        Ok(Self { engine, info })
    }
}

fn hypotheses(transcripts: Vec<Transcript>) -> Vec<Hypothesis> {
    transcripts
        .into_iter()
        .map(|t| Hypothesis {
            text: t.text,
            is_final: t.is_final,
            lang: t.lang.map(Lang::from),
        })
        .collect()
}

impl Recognizer for Streaming {
    fn describe(&self) -> EngineInfo {
        self.info.clone()
    }

    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Hypothesis>, EngineError> {
        self.engine
            .accept(samples)
            .map(hypotheses)
            .map_err(|e| EngineError(e.to_string()))
    }

    fn finish(&mut self) -> Result<Vec<Hypothesis>, EngineError> {
        self.engine
            .finish()
            .map(hypotheses)
            .map_err(|e| EngineError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_map_both_ways() {
        for lang in [Lang::Fr, Lang::En] {
            assert_eq!(Lang::from(jarvis_protocol::Lang::from(lang)), lang);
        }
        assert_eq!(Lang::Fr.code(), "fr");
    }

    #[test]
    fn transcripts_become_hypotheses_with_their_language() {
        let out = hypotheses(vec![Transcript {
            text: "Bonjour.".into(),
            is_final: true,
            lang: Some(jarvis_protocol::Lang::Fr),
        }]);
        assert_eq!(
            out,
            [Hypothesis {
                text: "Bonjour.".into(),
                is_final: true,
                lang: Some(Lang::Fr),
            }]
        );
    }

    #[test]
    fn a_missing_model_is_an_engine_error() {
        let settings = TransducerSettings {
            threads: 2,
            end_silence: std::time::Duration::from_millis(800),
            max_utterance: std::time::Duration::from_secs(20),
            silence_without_text: std::time::Duration::from_millis(2_400),
            lang: None,
            replay_after_text: std::time::Duration::from_secs(1),
            replay_without_text: std::time::Duration::ZERO,
            name_boost: false,
        };
        let error = Streaming::open(Path::new("no-such-model"), &settings).unwrap_err();
        assert!(error.0.contains("not found"), "{error}");
        assert_eq!(
            model_name(Path::new("/models/nemotron-560ms")),
            "nemotron-560ms"
        );
    }
}

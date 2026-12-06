//! Models that transcribe a whole piece of audio at once, run by
//! sherpa-onnx's offline recognizer: Parakeet TDT and Canary.

use std::fmt;
use std::path::Path;

use sherpa_onnx::{
    OfflineCanaryModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineTransducerModelConfig,
};

use crate::metrics::normalize::Lang;
use crate::replay::EngineError;
use crate::wav::SAMPLE_RATE;

/// Which offline model a folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OfflineKind {
    /// `NeMo` Parakeet TDT: a transducer that finds the language itself.
    Parakeet,
    /// `NeMo` Canary: an encoder-decoder told the language to transcribe.
    Canary {
        /// The language of the speech, given beforehand.
        lang: Lang,
    },
}

/// A loaded offline model.
pub struct OfflineModel {
    recognizer: OfflineRecognizer,
}

impl fmt::Debug for OfflineModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfflineModel").finish_non_exhaustive()
    }
}

/// A model file in `dir`, as a sherpa-onnx argument.
fn file(dir: &Path, name: &str) -> Result<String, EngineError> {
    let path = dir.join(name);
    if !path.is_file() {
        return Err(EngineError(format!(
            "model file not found: {}",
            path.display()
        )));
    }
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| EngineError(format!("path is not UTF-8: {}", path.display())))
}

impl OfflineModel {
    /// Loads the int8 model of `kind` in `dir`, as sherpa-onnx packages it.
    ///
    /// # Errors
    ///
    /// When a file is missing or sherpa-onnx refuses the model.
    pub fn open(dir: &Path, kind: OfflineKind, threads: u16) -> Result<Self, EngineError> {
        if threads == 0 {
            return Err(EngineError("threads must be at least 1".into()));
        }
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.tokens = Some(file(dir, "tokens.txt")?);
        config.model_config.num_threads = i32::from(threads);
        config.model_config.provider = Some("cpu".into());
        config.decoding_method = Some("greedy_search".into());
        match kind {
            OfflineKind::Parakeet => {
                config.model_config.transducer = OfflineTransducerModelConfig {
                    encoder: Some(file(dir, "encoder.int8.onnx")?),
                    decoder: Some(file(dir, "decoder.int8.onnx")?),
                    joiner: Some(file(dir, "joiner.int8.onnx")?),
                };
                config.model_config.model_type = Some("nemo_transducer".into());
            }
            OfflineKind::Canary { lang } => {
                let lang = lang.code();
                config.model_config.canary = OfflineCanaryModelConfig {
                    encoder: Some(file(dir, "encoder.int8.onnx")?),
                    decoder: Some(file(dir, "decoder.int8.onnx")?),
                    src_lang: Some(lang.into()),
                    tgt_lang: Some(lang.into()),
                    use_pnc: true,
                };
            }
        }
        let recognizer = OfflineRecognizer::create(&config).ok_or_else(|| {
            EngineError(format!(
                "sherpa-onnx refused the model in {}",
                dir.display()
            ))
        })?;
        Ok(Self { recognizer })
    }

    /// Transcribes `samples`, 16 kHz mono.
    ///
    /// # Errors
    ///
    /// When sherpa-onnx gives no result.
    pub fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(SAMPLE_RATE.cast_signed(), samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| EngineError("sherpa-onnx gave no result".into()))?;
        Ok(result.text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_and_zero_threads_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let error = OfflineModel::open(dir.path(), OfflineKind::Parakeet, 2).unwrap_err();
        assert!(error.0.contains("tokens.txt"), "{error}");
        std::fs::write(dir.path().join("tokens.txt"), b"").unwrap();
        let canary = OfflineKind::Canary { lang: Lang::Fr };
        let error = OfflineModel::open(dir.path(), canary, 2).unwrap_err();
        assert!(error.0.contains("encoder.int8.onnx"), "{error}");
        let error = OfflineModel::open(dir.path(), canary, 0).unwrap_err();
        assert!(error.0.contains("threads"), "{error}");
    }
}

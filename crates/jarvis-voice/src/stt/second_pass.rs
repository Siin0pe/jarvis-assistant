//! The second pass of the medium and heavy recognition models (ADR-0100),
//! run by sherpa-onnx's offline recognizer: once Nemotron's stream has ended
//! a request, the whole of its audio is transcribed again. Canary 180M Flash
//! is told the user's language; Parakeet TDT 0.6B v3 finds it itself. Both
//! as sherpa-onnx packages them, int8, in `<models>/<id>/`.

use std::fmt;
use std::path::Path;

use jarvis_protocol::{Lang, RecognitionModel};
use sherpa_onnx::{
    OfflineCanaryModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineTransducerModelConfig,
};

use super::ports::SttError;
use super::two_pass::Retranscriber;
use crate::vad::SAMPLE_RATE;

/// Inference threads of the second pass: those of the stream
/// (`TransducerSettings::NEMOTRON`), which waits for it on the same thread.
pub const SECOND_PASS_THREADS: i32 = 2;

/// Which offline model a folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// An encoder-decoder told the language to transcribe.
    Canary,
    /// A transducer that finds the language itself.
    Parakeet,
}

/// A loaded second pass.
pub struct SecondPass {
    recognizer: OfflineRecognizer,
    kind: Kind,
}

impl fmt::Debug for SecondPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecondPass")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// A model file in `dir`, as a sherpa-onnx argument.
fn file(dir: &Path, name: &str) -> Result<String, SttError> {
    let path = dir.join(name);
    if !path.is_file() {
        return Err(SttError::ModelNotFound { path });
    }
    path.to_str()
        .map(str::to_owned)
        .ok_or(SttError::PathNotUtf8 { path })
}

/// The language as Canary names it.
const fn code(lang: Lang) -> &'static str {
    lang.code()
}

/// sherpa-onnx's settings for the second pass of `model` in `dir`; `None`
/// for the light model, which has none.
fn config(
    dir: &Path,
    model: RecognitionModel,
) -> Result<Option<(OfflineRecognizerConfig, Kind)>, SttError> {
    let kind = match model {
        RecognitionModel::Light => return Ok(None),
        RecognitionModel::Medium => Kind::Canary,
        RecognitionModel::Heavy => Kind::Parakeet,
    };
    let mut config = OfflineRecognizerConfig::default();
    config.model_config.tokens = Some(file(dir, "tokens.txt")?);
    config.model_config.num_threads = SECOND_PASS_THREADS;
    config.model_config.provider = Some("cpu".to_owned());
    config.decoding_method = Some("greedy_search".to_owned());
    let encoder = Some(file(dir, "encoder.int8.onnx")?);
    let decoder = Some(file(dir, "decoder.int8.onnx")?);
    match kind {
        Kind::Canary => {
            // The language of each request is set on its stream.
            config.model_config.canary = OfflineCanaryModelConfig {
                encoder,
                decoder,
                src_lang: Some(code(Lang::Fr).to_owned()),
                tgt_lang: Some(code(Lang::Fr).to_owned()),
                use_pnc: true,
            };
        }
        Kind::Parakeet => {
            config.model_config.transducer = OfflineTransducerModelConfig {
                encoder,
                decoder,
                joiner: Some(file(dir, "joiner.int8.onnx")?),
            };
            config.model_config.model_type = Some("nemo_transducer".to_owned());
        }
    }
    Ok(Some((config, kind)))
}

impl SecondPass {
    /// The second pass of `model`, loaded from `dir`; `None` for the light
    /// model, which has none.
    ///
    /// # Errors
    ///
    /// [`SttError::ModelNotFound`] when a file is missing,
    /// [`SttError::PathNotUtf8`] for a path sherpa-onnx cannot take, and
    /// [`SttError::Refused`] when it refuses the model.
    pub fn load(dir: &Path, model: RecognitionModel) -> Result<Option<Self>, SttError> {
        let Some((config, kind)) = config(dir, model)? else {
            return Ok(None);
        };
        let recognizer = OfflineRecognizer::create(&config).ok_or_else(|| SttError::Refused {
            path: dir.to_path_buf(),
        })?;
        Ok(Some(Self { recognizer, kind }))
    }
}

impl Retranscriber for SecondPass {
    fn transcribe(&self, audio: &[f32], lang: Lang) -> Option<String> {
        let stream = self.recognizer.create_stream();
        if self.kind == Kind::Canary {
            stream.set_option("src_lang", code(lang));
            stream.set_option("tgt_lang", code(lang));
        }
        stream.accept_waveform(SAMPLE_RATE.cast_signed(), audio);
        self.recognizer.decode(&stream);
        let text = stream.get_result()?.text;
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::ModelPart;

    use super::{Kind, RecognitionModel, SECOND_PASS_THREADS, SttError, config};

    #[test]
    fn the_light_model_has_no_second_pass_and_the_others_name_their_files() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            config(dir.path(), RecognitionModel::Light)
                .unwrap()
                .is_none()
        );
        let missing = config(dir.path(), RecognitionModel::Heavy).unwrap_err();
        assert!(
            matches!(missing, SttError::ModelNotFound { .. }),
            "{missing}"
        );

        for name in ["tokens.txt", "encoder.int8.onnx", "decoder.int8.onnx"] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let (canary, kind) = config(dir.path(), RecognitionModel::Medium)
            .unwrap()
            .unwrap();
        assert_eq!(kind, Kind::Canary);
        assert_eq!(canary.model_config.num_threads, SECOND_PASS_THREADS);
        assert!(canary.model_config.canary.encoder.is_some());
        // Parakeet needs its joiner too.
        let missing = config(dir.path(), RecognitionModel::Heavy).unwrap_err();
        assert!(
            matches!(&missing, SttError::ModelNotFound { path } if path.ends_with("joiner.int8.onnx")),
            "{missing}"
        );
        std::fs::write(dir.path().join("joiner.int8.onnx"), b"").unwrap();
        let (parakeet, kind) = config(dir.path(), RecognitionModel::Heavy)
            .unwrap()
            .unwrap();
        assert_eq!(kind, Kind::Parakeet);
        assert_eq!(
            parakeet.model_config.model_type.as_deref(),
            Some("nemo_transducer")
        );
    }

    #[test]
    fn every_recognition_model_is_installed_by_the_application_for_listening() {
        let manifest = jarvis_models::Manifest::bundled().unwrap();
        for model in RecognitionModel::ALL {
            let entry = manifest.model(model.model_id()).unwrap();
            assert_eq!(entry.app, Some(ModelPart::Listening), "{model:?}");
        }
    }
}

//! The wake word of the prototype: sherpa-onnx's `KeywordSpotter`, a small
//! streaming transducer that listens for a list of keywords (JAR-87).
//!
//! openWakeWord's « hey jarvis », the spec's model, runs through `ort`,
//! which exists only as release candidates that ADR-0008 refuses; the
//! keyword spotter ships with sherpa-onnx 2.0.3, already linked. JAR-91
//! measures how well each hears « Jarvis »: this prototype measures what
//! the spotter costs while it listens.

use std::path::{Path, PathBuf};

use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineModelConfig, OnlineStream};

use crate::replay::EngineInfo;
use jarvis_voice::SAMPLE_RATE;

/// What the spotter needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotterSettings {
    /// Folder of a sherpa-onnx keyword spotting model: `encoder*.onnx`,
    /// `decoder*.onnx`, `joiner*.onnx` (their int8 variant when present)
    /// and `tokens.txt`.
    pub model_dir: PathBuf,
    /// The keywords, one per line, as the model's tokens followed by
    /// `@<name>` (sherpa-onnx's `keywords.txt` format).
    pub keywords: String,
    /// Inference threads.
    pub threads: u16,
}

/// Why the spotter could not start.
#[derive(Debug, thiserror::Error)]
pub enum SpotterError {
    /// A model file is missing.
    #[error("no {what} in {dir}")]
    MissingFile {
        /// Which file.
        what: &'static str,
        /// The folder searched.
        dir: PathBuf,
    },
    /// The folder cannot be listed.
    #[error("cannot read {dir}")]
    Folder {
        /// The folder.
        dir: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// A path is not UTF-8, which sherpa-onnx's C API needs.
    #[error("path is not UTF-8: {0}")]
    Path(PathBuf),
    /// The keywords hold a NUL, on which sherpa-onnx's Rust API panics.
    #[error("the keywords hold a NUL character")]
    Nul,
    /// sherpa-onnx refused the model or the keywords.
    #[error("sherpa-onnx cannot load the keyword spotter in {0}")]
    Load(PathBuf),
}

/// A keyword spotter listening to one stream.
pub struct Spotter {
    spotter: KeywordSpotter,
    stream: OnlineStream,
}

impl std::fmt::Debug for Spotter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spotter").finish_non_exhaustive()
    }
}

impl Spotter {
    /// Loads the model and the keywords.
    ///
    /// # Errors
    ///
    /// A [`SpotterError`] when a file is missing, the keywords hold a NUL,
    /// or sherpa-onnx refuses them.
    pub fn open(settings: &SpotterSettings) -> Result<Self, SpotterError> {
        if settings.keywords.contains('\0') {
            return Err(SpotterError::Nul);
        }
        let dir = settings.model_dir.as_path();
        let files = model_files(dir)?;
        let utf8 = |path: &Path| {
            path.to_str()
                .map(str::to_owned)
                .ok_or_else(|| SpotterError::Path(path.to_owned()))
        };
        let mut model = OnlineModelConfig {
            tokens: Some(utf8(&dir.join("tokens.txt"))?),
            num_threads: i32::from(settings.threads),
            ..Default::default()
        };
        model.transducer.encoder = Some(utf8(&files.encoder)?);
        model.transducer.decoder = Some(utf8(&files.decoder)?);
        model.transducer.joiner = Some(utf8(&files.joiner)?);
        // The other settings keep sherpa-onnx's defaults (2.0.3: 4 active
        // paths, 1 trailing blank, score 1.0, threshold 0.25).
        let config = KeywordSpotterConfig {
            model_config: model,
            keywords_buf: Some(settings.keywords.clone()),
            ..Default::default()
        };
        if !dir.join("tokens.txt").is_file() {
            return Err(SpotterError::MissingFile {
                what: "tokens.txt",
                dir: dir.to_owned(),
            });
        }
        let spotter =
            KeywordSpotter::create(&config).ok_or_else(|| SpotterError::Load(dir.to_owned()))?;
        let stream = spotter.create_stream();
        Ok(Self { spotter, stream })
    }

    /// What the report says of the spotter.
    #[must_use]
    pub fn info(settings: &SpotterSettings) -> EngineInfo {
        EngineInfo {
            name: "sherpa-onnx-kws".to_owned(),
            model: crate::engines::model_name(&settings.model_dir),
            version: crate::engines::sherpa_onnx_version(),
            threads: u32::from(settings.threads),
        }
    }

    /// Listens to 16 kHz samples and decodes what is ready: the number of
    /// keywords heard in them.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        self.stream
            .accept_waveform(SAMPLE_RATE.cast_signed(), samples);
        let mut heard = 0;
        while self.spotter.is_ready(&self.stream) {
            self.spotter.decode(&self.stream);
            if self
                .spotter
                .get_result(&self.stream)
                .is_some_and(|result| !result.keyword.is_empty())
            {
                heard += 1;
                // As sherpa-onnx's examples do: the next keyword is
                // searched from here.
                self.spotter.reset(&self.stream);
            }
        }
        heard
    }
}

/// The three networks of a transducer.
struct ModelFiles {
    encoder: PathBuf,
    decoder: PathBuf,
    joiner: PathBuf,
}

/// Finds each network in `dir`, its int8 variant first.
fn model_files(dir: &Path) -> Result<ModelFiles, SpotterError> {
    let names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|source| SpotterError::Folder {
            dir: dir.to_owned(),
            source,
        })?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let find = |what: &'static str| {
        let mut candidates: Vec<&String> = names
            .iter()
            .filter(|name| {
                name.starts_with(what)
                    && Path::new(name)
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("onnx"))
            })
            .collect();
        // int8 first, then by name, so the choice does not depend on the
        // order of the folder.
        candidates.sort_by_key(|name| (!name.ends_with(".int8.onnx"), name.as_str()));
        candidates
            .first()
            .map(|name| dir.join(name))
            .ok_or_else(|| SpotterError::MissingFile {
                what,
                dir: dir.to_owned(),
            })
    };
    Ok(ModelFiles {
        encoder: find("encoder")?,
        decoder: find("decoder")?,
        joiner: find("joiner")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_int8_networks_are_chosen() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "encoder-epoch-12.onnx",
            "encoder-epoch-12.int8.onnx",
            "decoder-epoch-12.onnx",
            "joiner-epoch-12.int8.onnx",
            "tokens.txt",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let files = model_files(dir.path()).unwrap();
        assert_eq!(files.encoder, dir.path().join("encoder-epoch-12.int8.onnx"));
        assert_eq!(files.decoder, dir.path().join("decoder-epoch-12.onnx"));
        assert_eq!(files.joiner, dir.path().join("joiner-epoch-12.int8.onnx"));
    }

    #[test]
    fn a_missing_network_or_a_nul_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("encoder.onnx"), b"").unwrap();
        let settings = SpotterSettings {
            model_dir: dir.path().to_owned(),
            keywords: "▁JA R VI S @JARVIS".to_owned(),
            threads: 1,
        };
        assert!(matches!(
            Spotter::open(&settings),
            Err(SpotterError::MissingFile {
                what: "decoder",
                ..
            })
        ));
        let nul = SpotterSettings {
            keywords: "a\0b".to_owned(),
            ..settings
        };
        assert!(matches!(Spotter::open(&nul), Err(SpotterError::Nul)));
    }
}

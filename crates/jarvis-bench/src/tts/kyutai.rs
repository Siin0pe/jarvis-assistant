//! Kyutai's Pocket TTS through Kyutai's own model code (`vendor/pocket-tts`
//! on the xn-ptts fork, ADR-0244), behind the queue's [`TtsEngine`]: the
//! bench's adapter. Unlike sherpa-onnx 2.0.3, it loads Kyutai's predefined
//! voices, which are states of the model after the voice's recording, so no
//! recording is read again at each sentence.
//!
//! A voice is a folder as `models.lock` installs it (`pocket-tts-fr-estelle`):
//! `model.safetensors`, `tokenizer.json` and one voice state,
//! `<voice>.safetensors`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use jarvis_protocol::Lang;
use jarvis_voice::{Speech, TtsEngine, TtsError};
use pocket_tts::model::CpuBackend;
use pocket_tts::{Config, LoadOptions, TtsModel, VoiceState};

use crate::replay::EngineInfo;

/// The files of a voice folder besides its voice state.
const MODEL_FILE: &str = "model.safetensors";
const TOKENIZER_FILE: &str = "tokenizer.json";

/// The precision of the weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// f32 weights.
    F32,
    /// int8 weights (xn's `Q8_0`), quantized at load.
    Int8,
}

impl Precision {
    /// ADR-0244: int8 only where it is faster, on a processor with AVX2 and
    /// FMA and a build whose int8 kernels use them. xn picks those
    /// kernels when it is compiled, so a build without AVX2 has slow ones
    /// even on a processor with it. On aarch64, NEON is always there.
    #[must_use]
    pub fn for_this_machine() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            if jarvis_voice::int8_kernels_usable(
                cfg!(target_feature = "avx2"),
                jarvis_voice::CpuFeatures::detect(),
            ) {
                Self::Int8
            } else {
                Self::F32
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            Self::Int8
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            Self::F32
        }
    }
}

/// How to run the voices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KyutaiSettings {
    /// The voice folder of each language.
    pub voices: Vec<(Lang, PathBuf)>,
    /// The precision of the weights.
    pub precision: Precision,
    /// Threads of xn's tensor operations (Kyutai's command uses 4).
    pub threads: usize,
}

/// Why a voice could not load.
#[derive(Debug, thiserror::Error)]
pub enum KyutaiError {
    /// The folder lacks a file.
    #[error("missing {0}")]
    Missing(PathBuf),
    /// The folder exists but cannot be listed: access refused, a disk error,
    /// a file where the folder should be.
    #[error("cannot read the voice folder {path}")]
    ReadFolder {
        /// The folder.
        path: PathBuf,
        /// The system's reason.
        #[source]
        source: std::io::Error,
    },
    /// The folder holds no voice state, or more than one.
    #[error("{0} must hold exactly one voice state (.safetensors) besides {MODEL_FILE}")]
    VoiceState(PathBuf),
    /// A path is not UTF-8.
    #[error("path is not UTF-8: {0}")]
    Utf8(PathBuf),
    /// The model code refused the files.
    #[error("cannot load the voice of {lang:?}: {source:#}")]
    Load {
        /// The voice's language.
        lang: Lang,
        /// What the model code said.
        source: anyhow::Error,
    },
}

/// The model of a language and its voice, at one precision.
enum Loaded {
    F32(Voice<xn::Unquantized<f32, xn::CpuDevice>>),
    Int8(Voice<xn::quantized::Q80F32>),
}

struct Voice<Q: CpuBackend> {
    model: TtsModel<Q>,
    state: VoiceState<Q>,
}

/// Pocket TTS voices, one per language.
pub struct KyutaiTts {
    voices: HashMap<Lang, Loaded>,
}

impl std::fmt::Debug for KyutaiTts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KyutaiTts")
            .field("voices", &self.voices.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl KyutaiTts {
    /// Loads the model and the voice state of each language.
    ///
    /// # Errors
    ///
    /// A [`KyutaiError`] when a file is missing or the model code refuses
    /// the files.
    pub fn load(settings: &KyutaiSettings) -> Result<Self, KyutaiError> {
        xn::set_num_threads(settings.threads.max(1));
        let mut voices = HashMap::new();
        for (lang, dir) in &settings.voices {
            let files = VoiceFiles::find(*lang, dir)?;
            let loaded = match settings.precision {
                Precision::F32 => Loaded::F32(files.load()?),
                Precision::Int8 => Loaded::Int8(files.load()?),
            };
            voices.insert(*lang, loaded);
        }
        Ok(Self { voices })
    }

    /// What the report says of this engine.
    #[must_use]
    pub fn info(settings: &KyutaiSettings) -> EngineInfo {
        let folders: Vec<String> = settings
            .voices
            .iter()
            .map(|(_, dir)| {
                dir.file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
            })
            .collect();
        EngineInfo {
            name: "kyutai-pocket".to_owned(),
            model: format!("{}, {:?}", folders.join(" + "), settings.precision),
            version: "pocket-tts 4.0.1 (vendored, xn-ptts 7efa269)".to_owned(),
            threads: u32::try_from(settings.threads).unwrap_or(u32::MAX),
        }
    }
}

/// The files of a voice folder.
struct VoiceFiles {
    lang: Lang,
    language: &'static str,
    model: String,
    tokenizer: String,
    state: String,
}

impl VoiceFiles {
    fn find(lang: Lang, dir: &Path) -> Result<Self, KyutaiError> {
        let language = match lang {
            Lang::Fr => "french",
            Lang::En => "english",
        };
        let model = existing(dir, MODEL_FILE)?;
        let tokenizer = existing(dir, TOKENIZER_FILE)?;
        let states = voice_states(dir, entries(dir)?)?;
        let [state] = states.as_slice() else {
            return Err(KyutaiError::VoiceState(dir.to_path_buf()));
        };
        Ok(Self {
            lang,
            language,
            model,
            tokenizer,
            state: utf8(state)?,
        })
    }

    fn load<Q: CpuBackend>(&self) -> Result<Voice<Q>, KyutaiError> {
        let load = || -> anyhow::Result<Voice<Q>> {
            let (mut config, origin) = Config::load(Some(self.language), None)?;
            // The config names Kyutai's files on Hugging Face; the voice
            // folder holds them, downloaded by `models.lock`.
            config.weights_path = Some(self.model.clone());
            config.weights_path_without_voice_cloning = None;
            config
                .flow_lm
                .lookup_table
                .tokenizer_path
                .clone_from(&self.tokenizer);
            let model = TtsModel::load(config, origin, &LoadOptions::default())?;
            let state = model.get_state_for_audio_prompt(&self.state, false)?;
            Ok(Voice { model, state })
        };
        load().map_err(|source| KyutaiError::Load {
            lang: self.lang,
            source,
        })
    }
}

/// The voice states among `dir`'s `entries`: the `.safetensors` files
/// besides the model. An entry that cannot be read refuses the folder,
/// rather than leaving a state out and choosing another.
fn voice_states(
    dir: &Path,
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
) -> Result<Vec<PathBuf>, KyutaiError> {
    let mut states = Vec::new();
    for entry in entries {
        let path = entry.map_err(|source| unreadable(dir, source))?;
        if path.extension().is_some_and(|ext| ext == "safetensors")
            && path.file_name().is_some_and(|name| name != MODEL_FILE)
        {
            states.push(path);
        }
    }
    Ok(states)
}

/// Why `path` is not there: Windows answers « not found » for a file inside
/// a path whose folder is itself a file, so `dir` is asked about too.
fn not_there(dir: &Path, path: PathBuf) -> KyutaiError {
    match std::fs::metadata(dir) {
        Ok(metadata) if !metadata.is_dir() => KyutaiError::ReadFolder {
            path: dir.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotADirectory, "not a folder"),
        },
        _ => KyutaiError::Missing(path),
    }
}

/// A folder that cannot be listed is missing when it is not there, and
/// unreadable otherwise: a folder Jarvis cannot read is never taken for one
/// that is not installed, so the user is never told to download a model
/// that is there but unreadable.
fn unreadable(dir: &Path, source: std::io::Error) -> KyutaiError {
    if source.kind() == std::io::ErrorKind::NotFound {
        KyutaiError::Missing(dir.to_path_buf())
    } else {
        KyutaiError::ReadFolder {
            path: dir.to_path_buf(),
            source,
        }
    }
}

/// `dir`'s file `name`, as sherpa-onnx takes it: missing only when the file
/// is not there, unreadable when the folder cannot be read (a file where the
/// folder should be, access refused).
fn existing(dir: &Path, name: &str) -> Result<String, KyutaiError> {
    let path = dir.join(name);
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return Err(not_there(dir, path));
        }
        Err(source) => return Err(unreadable(dir, source)),
    };
    if metadata.is_file() {
        utf8(&path)
    } else {
        Err(KyutaiError::Missing(path))
    }
}

/// `dir`'s entries, as paths: a folder that cannot be listed is missing only
/// when it is not there.
fn entries(dir: &Path) -> Result<impl Iterator<Item = std::io::Result<PathBuf>>, KyutaiError> {
    Ok(std::fs::read_dir(dir)
        .map_err(|source| unreadable(dir, source))?
        .map(|entry| entry.map(|entry| entry.path())))
}

fn utf8(path: &Path) -> Result<String, KyutaiError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| KyutaiError::Utf8(path.to_path_buf()))
}

impl<Q: CpuBackend> Voice<Q> {
    fn speak(&self, text: &str) -> Result<Speech, TtsError> {
        let mut samples = Vec::new();
        let mut on_chunk = |pcm: &[f32]| -> anyhow::Result<()> {
            samples.extend_from_slice(pcm);
            Ok(())
        };
        self.model
            .generate_audio_stream(
                &self.state,
                text,
                pocket_tts::defaults::MAX_TOKEN_PER_CHUNK,
                None,
                &AtomicBool::new(false),
                &mut on_chunk,
            )
            .map_err(|error| TtsError::Synthesis(format!("{error:#}")))?;
        let sample_rate = u32::try_from(self.model.sample_rate())
            .map_err(|_too_large| TtsError::Synthesis("sample rate out of range".to_owned()))?;
        Ok(Speech {
            samples,
            sample_rate,
        })
    }
}

impl TtsEngine for KyutaiTts {
    /// The whole sentence: the queue's port takes a sentence's speech at
    /// once, so the model's frame by frame streaming is not used here.
    fn synthesize(&mut self, text: &str, lang: Lang) -> Result<Speech, TtsError> {
        match self.voices.get(&lang).ok_or(TtsError::NoVoice { lang })? {
            Loaded::F32(voice) => voice.speak(text),
            Loaded::Int8(voice) => voice.speak(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        KyutaiError, KyutaiSettings, KyutaiTts, Lang, MODEL_FILE, Path, PathBuf, Precision,
        TOKENIZER_FILE, entries, unreadable, voice_states,
    };

    fn settings(voices: Vec<(Lang, PathBuf)>) -> KyutaiSettings {
        KyutaiSettings {
            voices,
            precision: Precision::F32,
            threads: 1,
        }
    }

    #[test]
    fn a_folder_needs_the_model_the_tokenizer_and_one_voice_state() {
        let dir = tempfile::tempdir().unwrap();
        let load = || KyutaiTts::load(&settings(vec![(Lang::Fr, dir.path().to_path_buf())]));
        assert!(matches!(load(), Err(KyutaiError::Missing(path)) if path.ends_with(MODEL_FILE)));
        std::fs::write(dir.path().join(MODEL_FILE), b"").unwrap();
        assert!(
            matches!(load(), Err(KyutaiError::Missing(path)) if path.ends_with(TOKENIZER_FILE))
        );
        std::fs::write(dir.path().join(TOKENIZER_FILE), b"").unwrap();
        assert!(matches!(load(), Err(KyutaiError::VoiceState(_))));
        std::fs::write(dir.path().join("estelle.safetensors"), b"").unwrap();
        std::fs::write(dir.path().join("azelma.safetensors"), b"").unwrap();
        assert!(matches!(load(), Err(KyutaiError::VoiceState(_))));
        std::fs::remove_file(dir.path().join("azelma.safetensors")).unwrap();
        // Every file is there: the model code reads them, and refuses
        // these empty ones.
        assert!(matches!(
            load(),
            Err(KyutaiError::Load { lang: Lang::Fr, .. })
        ));
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_not_a_missing_model() {
        let not_found = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert!(matches!(
            unreadable(Path::new("voices/fr"), not_found),
            KyutaiError::Missing(path) if path.as_path() == Path::new("voices/fr")
        ));
        let refused = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert!(matches!(
            unreadable(Path::new("voices/fr"), refused),
            KyutaiError::ReadFolder { .. }
        ));
    }

    /// An entry the system refuses is not skipped: a state silently left
    /// out could make the bench choose another voice.
    #[test]
    fn an_unreadable_entry_refuses_the_folder() {
        let dir = Path::new("/voices/fr");
        let entries = [
            Ok(PathBuf::from("/voices/fr/model.safetensors")),
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
            Ok(PathBuf::from("/voices/fr/estelle.safetensors")),
        ];
        let error = voice_states(dir, entries.into_iter()).unwrap_err();
        assert!(
            matches!(&error, KyutaiError::ReadFolder { path, .. } if path.as_path() == dir),
            "{error:?}"
        );
    }

    /// A file where the voice folder should be is unreadable, not a model the
    /// user has to download: the check asks the system about the folder before
    /// it looks for a model file inside it.
    #[test]
    fn a_file_where_the_voice_folder_should_be_is_not_a_missing_model() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("not-a-folder");
        std::fs::write(&file, b"").unwrap();
        let error = KyutaiTts::load(&settings(vec![(Lang::Fr, file.clone())])).unwrap_err();
        assert!(
            matches!(&error, KyutaiError::ReadFolder { path, .. } if path == &file),
            "{error:?}"
        );
    }

    /// Listing tells an absent folder from one it cannot read, before the
    /// voice states are looked for.
    #[test]
    fn listing_a_folder_that_is_a_file_is_not_a_missing_folder() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("a-file");
        std::fs::write(&file, b"").unwrap();
        let error = entries(&file).err().unwrap();
        assert!(
            matches!(&error, KyutaiError::ReadFolder { path, .. } if path == &file),
            "{error:?}"
        );
        let missing = entries(&parent.path().join("no-such-folder"))
            .err()
            .unwrap();
        assert!(
            matches!(&missing, KyutaiError::Missing(path) if path.ends_with("no-such-folder")),
            "{missing:?}"
        );
    }

    #[test]
    fn int8_needs_avx2_and_fma_in_the_build_and_the_processor() {
        let expected = if cfg!(target_arch = "aarch64")
            || jarvis_voice::int8_kernels_usable(
                cfg!(target_feature = "avx2"),
                jarvis_voice::CpuFeatures::detect(),
            ) {
            Precision::Int8
        } else {
            Precision::F32
        };
        assert_eq!(Precision::for_this_machine(), expected);
    }
}

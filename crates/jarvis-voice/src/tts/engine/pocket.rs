//! Kyutai's Pocket TTS as the voice loader (ADR-0042, JAR-128), through
//! Kyutai's model code vendored in `vendor/pocket-tts`.
//!
//! A voice's folder is what `models.lock` installs: `model.safetensors`,
//! `tokenizer.json` and one voice state, `<voice>.safetensors`: the model's
//! state after Kyutai's recording of the voice, loaded as it is, so no
//! recording is read at each sentence. The speech comes out frame by frame
//! (80 ms at 24 kHz), each frame a part the speaker plays at once.
//!
//! Precision: int8 only where the build and the processor have AVX2 and
//! FMA, f32 otherwise (ADR-0042). xn chooses its int8 kernels when it is
//! compiled, so a build without AVX2 has slow ones on any processor; the
//! application picks the `x86-64-v3` build at launch on such a processor
//! ([`CpuFeatures`](crate::kernels::CpuFeatures), JAR-179).
//!
//! Threads: xn's own, one per processor. Its `set_num_threads` sets the
//! process's environment (`RAYON_NUM_THREADS`), which is not sound once
//! Jarvis runs threads, so Jarvis does not call it. On the reference machine
//! that is 4, the count Kyutai's command chooses. Generation runs on the
//! speaker's synthesis thread, and xn's workers and Kyutai's decoder are
//! started by the voice's threads, all raised above other programs (on
//! Linux, a thread inherits its creator's priority).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use jarvis_models::VoiceEngine;
use jarvis_protocol::Lang;
use pocket_tts::model::CpuBackend;
use pocket_tts::{Config, LoadOptions, TtsModel, VoiceState};
use tokio_util::sync::CancellationToken;
use xn::{CpuDevice, Unquantized, quantized::Q80F32};

use super::ports::{VoiceLoader, VoiceModel};
use super::sherpa::{folder_error, utf8};
use crate::tts::ports::{Speech, TtsError};
use crate::tts::voices::{CatalogVoice, VoiceSetupError};

/// How often a sentence's stop is checked while it is computed.
const STOP_POLL: Duration = Duration::from_millis(10);

/// The model's weights in a voice's folder.
const MODEL_FILE: &str = "model.safetensors";
/// Its tokenizer.
const TOKENIZER_FILE: &str = "tokenizer.json";

/// The precision of the weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Precision {
    /// f32 weights.
    F32,
    /// int8 weights (xn's `Q8_0`), quantized as the model loads.
    Int8,
}

impl Precision {
    /// int8 where the build and the processor run xn's kernels (x86-64:
    /// AVX2 and FMA; aarch64: NEON, always there), f32 otherwise (ADR-0042).
    pub(crate) fn for_this_machine() -> Self {
        if int8_kernels_here() {
            Self::Int8
        } else {
            Self::F32
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn int8_kernels_here() -> bool {
    crate::kernels::int8_kernels_usable(
        cfg!(target_feature = "avx2"),
        crate::kernels::CpuFeatures::detect(),
    )
}

#[cfg(target_arch = "aarch64")]
fn int8_kernels_here() -> bool {
    true
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn int8_kernels_here() -> bool {
    false
}

pub(super) struct PocketLoader {
    precision: Precision,
}

impl PocketLoader {
    pub(super) fn new() -> Self {
        let precision = Precision::for_this_machine();
        tracing::info!(?precision, "Pocket TTS precision");
        Self { precision }
    }
}

impl VoiceLoader for PocketLoader {
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        if voice.engine != VoiceEngine::Pocket {
            return Err(VoiceSetupError::Engine {
                id: voice.id.clone(),
            });
        }
        // One voice per model: Kyutai's predefined voices are states, each
        // its own model in `models.lock`.
        if voice.speaker != 0 {
            return Err(VoiceSetupError::Speaker {
                id: voice.id.clone(),
                speaker: voice.speaker,
                speakers: 1,
            });
        }
        let files = VoiceFiles::find(&voice.dir)?;
        let model: Box<dyn VoiceModel> = match self.precision {
            Precision::F32 => Box::new(files.load::<Unquantized<f32, CpuDevice>>(voice)?),
            Precision::Int8 => Box::new(files.load::<Q80F32>(voice)?),
        };
        Ok(model)
    }
}

/// The files of a voice's folder, as the model code takes them.
struct VoiceFiles {
    model: String,
    tokenizer: String,
    state: String,
}

impl VoiceFiles {
    fn find(dir: &Path) -> Result<Self, VoiceSetupError> {
        let unreadable = |err: std::io::Error| folder_error(dir, &err);
        let mut states = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(unreadable)? {
            let path = entry.map_err(unreadable)?.path();
            if path.extension().is_some_and(|ext| ext == "safetensors")
                && path.file_name().is_some_and(|name| name != MODEL_FILE)
            {
                states.push(path);
            }
        }
        let model = existing(&dir.join(MODEL_FILE))?;
        let tokenizer = existing(&dir.join(TOKENIZER_FILE))?;
        let state = match <[PathBuf; 1]>::try_from(states) {
            Ok([state]) => utf8(&state)?,
            Err(_) => return Err(VoiceSetupError::VoiceState(dir.to_path_buf())),
        };
        Ok(Self {
            model,
            tokenizer,
            state,
        })
    }

    fn load<Q: CpuBackend>(&self, voice: &CatalogVoice) -> Result<PocketVoice<Q>, VoiceSetupError> {
        let language = match voice.lang {
            Lang::Fr => "french",
            Lang::En => "english",
        };
        let load = || -> anyhow::Result<PocketVoice<Q>> {
            let (mut config, origin) = Config::load(Some(language), None)?;
            // The config names Kyutai's files on Hugging Face: the voice's
            // folder holds them, installed from `models.lock`.
            config.weights_path = Some(self.model.clone());
            config.weights_path_without_voice_cloning = None;
            config
                .flow_lm
                .lookup_table
                .tokenizer_path
                .clone_from(&self.tokenizer);
            let model = TtsModel::load(config, origin, &LoadOptions::default())?;
            let state = model.get_state_for_audio_prompt(&self.state, false)?;
            let sample_rate = u32::try_from(model.sample_rate())?;
            Ok(PocketVoice {
                model,
                state,
                sample_rate,
            })
        };
        load().map_err(|error| VoiceSetupError::Model {
            id: voice.id.clone(),
            reason: format!("{error:#}"),
        })
    }
}

fn existing(path: &Path) -> Result<String, VoiceSetupError> {
    if path.is_file() {
        utf8(path)
    } else {
        Err(VoiceSetupError::MissingFile(path.to_path_buf()))
    }
}

/// A loaded Pocket TTS voice: the model of its language, and the voice's
/// state every sentence starts from.
struct PocketVoice<Q: CpuBackend> {
    model: TtsModel<Q>,
    state: VoiceState<Q>,
    sample_rate: u32,
}

/// Whether `text` has something to say: punctuation alone has no sound, and
/// the model refuses an empty text.
fn has_words(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

impl<Q: CpuBackend> VoiceModel for PocketVoice<Q> {
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError> {
        let mut samples = Vec::new();
        self.synthesize_parts(text, &CancellationToken::new(), &mut |part: Speech| {
            samples.extend_from_slice(&part.samples);
            true
        })?;
        Ok(Speech {
            samples,
            sample_rate: self.sample_rate,
        })
    }

    fn synthesize_parts(
        &self,
        text: &str,
        stop: &CancellationToken,
        part: &mut (dyn FnMut(Speech) -> bool + Send),
    ) -> Result<(), TtsError> {
        if !has_words(text) {
            return Ok(());
        }
        // The model checks `halt` before each frame. A watcher sets it within
        // `STOP_POLL` of a stop, so the computation ends within a frame of
        // it; a part nobody takes sets it too.
        let halt = AtomicBool::new(false);
        let sample_rate = self.sample_rate;
        let mut on_frame = |pcm: &[f32]| -> anyhow::Result<()> {
            if stop.is_cancelled()
                || halt.load(Ordering::Relaxed)
                || !part(Speech {
                    samples: pcm.to_vec(),
                    sample_rate,
                })
            {
                halt.store(true, Ordering::Relaxed);
            }
            Ok(())
        };
        let (done, finished) = mpsc::channel::<()>();
        let halted = &halt;
        std::thread::scope(|scope| {
            let watching = std::thread::Builder::new()
                .name("jarvis-tts-stop".to_owned())
                .spawn_scoped(scope, move || {
                    while let Err(RecvTimeoutError::Timeout) = finished.recv_timeout(STOP_POLL) {
                        if stop.is_cancelled() {
                            halted.store(true, Ordering::Relaxed);
                            return;
                        }
                    }
                });
            if let Err(error) = watching {
                // The sentence is spoken; a stop still cuts its sound, and
                // ends its computation at the next part.
                tracing::warn!(%error, "cannot watch the stop of a sentence");
            }
            let generated = self
                .model
                .generate_audio_stream(
                    &self.state,
                    text,
                    pocket_tts::defaults::MAX_TOKEN_PER_CHUNK,
                    None,
                    &halt,
                    &mut on_frame,
                )
                // The model code's message: the sentence is not in it (ENF-10).
                .map_err(|error| TtsError::Synthesis(format!("{error:#}")));
            // Ends the watcher at once.
            drop(done);
            generated
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::kernels::{CpuFeatures, int8_kernels_usable};

    use super::*;

    fn voice(dir: &Path) -> CatalogVoice {
        CatalogVoice {
            id: "pocket-tts-fr-estelle".to_owned(),
            lang: Lang::Fr,
            engine: VoiceEngine::Pocket,
            speaker: 0,
            dir: dir.to_path_buf(),
        }
    }

    fn load(voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError> {
        PocketLoader {
            precision: Precision::F32,
        }
        .load(voice)
    }

    #[test]
    fn a_folder_needs_the_model_the_tokenizer_and_one_voice_state() {
        let dir = tempfile::tempdir().unwrap();
        let voice = voice(dir.path());
        assert!(
            matches!(load(&voice), Err(VoiceSetupError::MissingFile(path)) if path.ends_with(MODEL_FILE))
        );
        std::fs::write(dir.path().join(MODEL_FILE), b"").unwrap();
        assert!(
            matches!(load(&voice), Err(VoiceSetupError::MissingFile(path)) if path.ends_with(TOKENIZER_FILE))
        );
        std::fs::write(dir.path().join(TOKENIZER_FILE), b"").unwrap();
        assert!(matches!(load(&voice), Err(VoiceSetupError::VoiceState(_))));
        std::fs::write(dir.path().join("estelle.safetensors"), b"").unwrap();
        std::fs::write(dir.path().join("azelma.safetensors"), b"").unwrap();
        assert!(matches!(load(&voice), Err(VoiceSetupError::VoiceState(_))));
        std::fs::remove_file(dir.path().join("azelma.safetensors")).unwrap();
        // Every file is there: the model code reads them and refuses these
        // empty ones, with its reason.
        let error = load(&voice).err().unwrap();
        assert!(
            matches!(&error, VoiceSetupError::Model { id, reason } if id == "pocket-tts-fr-estelle" && !reason.is_empty()),
            "{error:?}"
        );
    }

    #[test]
    fn a_missing_folder_is_a_model_to_download() {
        let voice = voice(Path::new("/nowhere/pocket-tts-fr-estelle"));
        assert!(matches!(load(&voice), Err(VoiceSetupError::MissingFile(_))));
    }

    #[test]
    fn another_engine_or_speaker_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let vits = CatalogVoice {
            engine: VoiceEngine::Vits,
            ..voice(dir.path())
        };
        assert!(matches!(load(&vits), Err(VoiceSetupError::Engine { .. })));
        let second = CatalogVoice {
            speaker: 1,
            ..voice(dir.path())
        };
        assert!(matches!(
            load(&second),
            Err(VoiceSetupError::Speaker { speakers: 1, .. })
        ));
    }

    #[test]
    fn punctuation_alone_has_nothing_to_say() {
        assert!(!has_words(" … !? "));
        assert!(has_words("Oui."));
        assert!(has_words("42"));
    }

    #[test]
    fn int8_needs_avx2_and_fma_in_the_build_and_the_processor() {
        let expected = if cfg!(target_arch = "aarch64")
            || int8_kernels_usable(cfg!(target_feature = "avx2"), CpuFeatures::detect())
        {
            Precision::Int8
        } else {
            Precision::F32
        };
        assert_eq!(Precision::for_this_machine(), expected);
        // The regression of JAR-179: a default x86-64 build speaks in f32
        // even on a processor with AVX2, because its int8 kernels are
        // scalar. The `x86-64-v3` build, picked at launch, is the one that
        // says int8 there.
        #[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
        assert_eq!(Precision::for_this_machine(), Precision::F32);
    }
}

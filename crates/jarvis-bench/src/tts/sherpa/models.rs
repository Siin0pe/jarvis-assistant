//! The files and generation settings of each model sherpa-onnx runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jarvis_protocol::Lang;
use sherpa_onnx::{
    GenerationConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig,
    OfflineTtsPocketModelConfig, OfflineTtsSupertonicModelConfig, OfflineTtsVitsModelConfig, Wave,
};

use super::settings::SherpaError;

/// The path of `name` in the model's folder, as sherpa-onnx takes it.
fn model_file(dir: &Path, name: &str) -> Result<Option<String>, SherpaError> {
    existing_file(&dir.join(name)).map(Some)
}

/// `path`, which must be a file, as sherpa-onnx takes it: missing only when
/// it is not there, unreadable when the folder cannot be read (a file where
/// the folder should be, access refused).
fn existing_file(path: &Path) -> Result<String, SherpaError> {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return Err(not_there(folder, path));
        }
        Err(source) => return Err(unreadable(folder, source)),
    };
    if metadata.is_file() {
        utf8(path)
    } else {
        Err(SherpaError::MissingFile(path.to_path_buf()))
    }
}

/// Why `path` is not there: Windows answers « not found » for a file inside
/// a path whose folder is itself a file, so `folder` is asked about too.
fn not_there(folder: &Path, path: &Path) -> SherpaError {
    match std::fs::metadata(folder) {
        Ok(metadata) if !metadata.is_dir() => SherpaError::ReadFolder {
            path: folder.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotADirectory, "not a folder"),
        },
        _ => SherpaError::MissingFile(path.to_path_buf()),
    }
}

/// A folder that cannot be read: missing only when it is not there, so a
/// folder Jarvis cannot read is never taken for a file to download.
fn unreadable(dir: &Path, source: std::io::Error) -> SherpaError {
    if source.kind() == std::io::ErrorKind::NotFound {
        SherpaError::MissingFile(dir.to_path_buf())
    } else {
        SherpaError::ReadFolder {
            path: dir.to_path_buf(),
            source,
        }
    }
}

fn speaker_id(sid: u32) -> Result<i32, SherpaError> {
    i32::try_from(sid).map_err(|_out_of_range| SherpaError::OutOfRange("the speaker id"))
}

/// The generation setting of a voice that speaks one language.
fn one_voice(lang: Lang, sid: u32) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    let config = GenerationConfig {
        sid: speaker_id(sid)?,
        ..Default::default()
    };
    Ok(HashMap::from([(lang, config)]))
}

/// Pocket TTS's files, and a reference recording per language.
pub(super) fn pocket(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    references: &[(Lang, PathBuf)],
    reference_seconds: f32,
    steps: i32,
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    model.pocket = OfflineTtsPocketModelConfig {
        lm_flow: model_file(dir, "lm_flow.int8.onnx")?,
        lm_main: model_file(dir, "lm_main.int8.onnx")?,
        encoder: model_file(dir, "encoder.onnx")?,
        decoder: model_file(dir, "decoder.int8.onnx")?,
        text_conditioner: model_file(dir, "text_conditioner.onnx")?,
        vocab_json: model_file(dir, "vocab.json")?,
        token_scores_json: model_file(dir, "token_scores.json")?,
        // One embedding per voice, computed once: the encoder does not run
        // again for every sentence.
        voice_embedding_cache_capacity: i32::try_from(references.len())
            .map_err(|_out_of_range| SherpaError::OutOfRange("the number of voices"))?,
    };
    let mut voices = HashMap::new();
    for (lang, path) in references {
        let wave = Wave::read(&utf8(path)?).ok_or_else(|| SherpaError::Voice(path.clone()))?;
        let extra = HashMap::from([(
            "max_reference_audio_len".to_owned(),
            reference_seconds.into(),
        )]);
        voices.insert(
            *lang,
            GenerationConfig {
                reference_audio: Some(wave.samples().to_vec()),
                reference_sample_rate: wave.sample_rate(),
                num_steps: steps,
                extra: Some(extra),
                ..Default::default()
            },
        );
    }
    Ok(voices)
}

/// Supertonic's files, and a speaker id per language.
pub(super) fn supertonic(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    speakers: &[(Lang, u32)],
    steps: i32,
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    model.supertonic = OfflineTtsSupertonicModelConfig {
        duration_predictor: model_file(dir, "duration_predictor.int8.onnx")?,
        text_encoder: model_file(dir, "text_encoder.int8.onnx")?,
        vector_estimator: model_file(dir, "vector_estimator.int8.onnx")?,
        vocoder: model_file(dir, "vocoder.int8.onnx")?,
        tts_json: model_file(dir, "tts.json")?,
        unicode_indexer: model_file(dir, "unicode_indexer.bin")?,
        voice_style: model_file(dir, "voice.bin")?,
    };
    let mut voices = HashMap::new();
    for (lang, sid) in speakers {
        let code = match lang {
            Lang::Fr => "fr",
            Lang::En => "en",
        };
        voices.insert(
            *lang,
            GenerationConfig {
                sid: speaker_id(*sid)?,
                num_steps: steps,
                extra: Some(HashMap::from([("lang".to_owned(), code.into())])),
                ..Default::default()
            },
        );
    }
    Ok(voices)
}

/// A VITS model, its tokens and its lexicon if it has one: one language.
pub(super) fn vits(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    (lang, sid): (Lang, u32),
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    let onnx = only_onnx(dir)?;
    let lexicon = dir.join("lexicon.txt");
    model.vits = OfflineTtsVitsModelConfig {
        model: Some(utf8(&onnx)?),
        tokens: model_file(dir, "tokens.txt")?,
        lexicon: if lexicon.is_file() {
            Some(utf8(&lexicon)?)
        } else {
            None
        },
        ..Default::default()
    };
    one_voice(lang, sid)
}

/// Kokoro's files and Misaki's English lexicon, then `extra` lexicons:
/// English only.
pub(super) fn kokoro(
    model: &mut OfflineTtsModelConfig,
    dir: &Path,
    speaker: u32,
    extra: &[PathBuf],
) -> Result<HashMap<Lang, GenerationConfig>, SherpaError> {
    let onnx = only_onnx(dir)?;
    let english = dir.join("lexicon-us-en.txt");
    let lexicons = std::iter::once(&english)
        .chain(extra)
        .map(|path| lexicon(path))
        .collect::<Result<Vec<_>, _>>()?;
    model.kokoro = OfflineTtsKokoroModelConfig {
        model: Some(utf8(&onnx)?),
        voices: model_file(dir, "voices.bin")?,
        tokens: model_file(dir, "tokens.txt")?,
        lexicon: Some(lexicons.join(",")),
        ..Default::default()
    };
    one_voice(Lang::En, speaker)
}

/// A lexicon's path as sherpa-onnx takes it in a list of lexicons.
fn lexicon(path: &Path) -> Result<String, SherpaError> {
    let text = existing_file(path)?;
    // sherpa-onnx splits its lexicon setting at commas.
    if text.contains(',') {
        return Err(SherpaError::Comma(path.to_path_buf()));
    }
    Ok(text)
}

/// The only `.onnx` file of `dir`.
fn only_onnx(dir: &Path) -> Result<PathBuf, SherpaError> {
    let entries = std::fs::read_dir(dir).map_err(|source| unreadable(dir, source))?;
    let mut onnx = Vec::new();
    for entry in entries {
        let path = entry.map_err(|source| unreadable(dir, source))?.path();
        if path.extension().is_some_and(|ext| ext == "onnx") {
            onnx.push(path);
        }
    }
    match <[PathBuf; 1]>::try_from(onnx) {
        Ok([path]) => Ok(path),
        Err(_) => Err(SherpaError::OnnxFile(dir.to_path_buf())),
    }
}

/// `path` as the UTF-8 string sherpa-onnx's C API takes.
fn utf8(path: &Path) -> Result<String, SherpaError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| SherpaError::Path(path.to_path_buf()))
}

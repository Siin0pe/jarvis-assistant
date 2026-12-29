use std::time::Duration;

use super::fake::CountingPriority;
use super::{
    STT_MODEL_ID, StreamingTransducer, SttError, TransducerFiles, TransducerSettings,
    recognizer_config,
};

fn settings() -> TransducerSettings {
    TransducerSettings {
        threads: 2,
        end_silence: Duration::from_millis(800),
        max_utterance: Duration::from_secs(20),
        silence_without_text: Duration::from_millis(2_400),
        lang: None,
        replay_after_text: Duration::from_secs(1),
        replay_without_text: Duration::from_millis(500),
        name_boost: false,
    }
}

/// A model folder whose `tokens.txt` is `tokens`, and its files.
fn model_with_tokens(tokens: &str) -> (tempfile::TempDir, TransducerFiles) {
    let dir = tempfile::tempdir().unwrap();
    for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx"] {
        std::fs::write(dir.path().join(name), b"").unwrap();
    }
    std::fs::write(dir.path().join("tokens.txt"), tokens).unwrap();
    let files = TransducerFiles::in_dir(dir.path()).unwrap();
    (dir, files)
}

/// The pieces of « Jarvis » in Nemotron's `tokens.txt`, among others.
const NAME_PIECES: &str =
    "<unk> 0\n▁ 2\ns 40\nr 59\nv 141\nvi 341\nar 422\nis 423\n▁Ja 604\n▁j 1021\n";

#[test]
fn nemotron_searches_a_beam_that_favours_the_name() {
    let (_dir, files) = model_with_tokens(NAME_PIECES);
    let config = recognizer_config(&files, &TransducerSettings::NEMOTRON).unwrap();
    assert_eq!(
        config.decoding_method.as_deref(),
        Some("modified_beam_search")
    );
    assert_eq!(config.max_active_paths, 4);
    assert_eq!(
        config.model_config.modeling_unit.as_deref(),
        Some("cjkchar")
    );
    assert_eq!(
        config.hotwords_buf.as_deref(),
        Some("▁Ja r v is\n▁Ja r vi s\n▁j ar v is".as_bytes())
    );
    assert!(
        (config.hotwords_score - 1.5).abs() < f32::EPSILON,
        "{}",
        config.hotwords_score
    );
    assert!((config.blank_penalty - 2.0).abs() < f32::EPSILON);
}

#[test]
fn without_the_boost_or_the_pieces_the_search_stays_greedy_without_hotwords() {
    let (_dir, files) = model_with_tokens(NAME_PIECES);
    let config = recognizer_config(&files, &settings()).unwrap();
    assert_eq!(config.decoding_method.as_deref(), Some("greedy_search"));
    assert!(config.hotwords_buf.is_none());

    let (_dir, files) = model_with_tokens("<unk> 0\n▁ 2\na 3\n");
    let config = recognizer_config(&files, &TransducerSettings::NEMOTRON).unwrap();
    assert_eq!(config.decoding_method.as_deref(), Some("greedy_search"));
    assert!(config.hotwords_buf.is_none());
}

#[test]
fn nemotron_is_given_the_blank_penalty_that_lets_it_write_the_name() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
        std::fs::write(dir.path().join(name), b"").unwrap();
    }
    let files = TransducerFiles::in_dir(dir.path()).unwrap();
    let config = recognizer_config(&files, &TransducerSettings::NEMOTRON).unwrap();
    assert!(
        (config.blank_penalty - 2.0).abs() < f32::EPSILON,
        "{}",
        config.blank_penalty
    );
    assert_eq!(config.model_config.num_threads, 2);
}

#[test]
fn settings_out_of_range_are_refused_before_the_model_is_read() {
    let files = TransducerFiles {
        encoder: "missing/encoder.onnx".into(),
        decoder: "missing/decoder.onnx".into(),
        joiner: "missing/joiner.onnx".into(),
        tokens: "missing/tokens.txt".into(),
    };
    let cases = [
        TransducerSettings {
            threads: 0,
            ..settings()
        },
        TransducerSettings {
            end_silence: Duration::ZERO,
            ..settings()
        },
        TransducerSettings {
            max_utterance: Duration::from_millis(800),
            ..settings()
        },
        TransducerSettings {
            replay_without_text: Duration::from_millis(5_001),
            ..settings()
        },
    ];
    for case in cases {
        let error = StreamingTransducer::open(&files, &case).unwrap_err();
        assert!(matches!(error, SttError::InvalidSettings { .. }), "{error}");
    }
    let error = StreamingTransducer::open(&files, &settings()).unwrap_err();
    assert!(matches!(error, SttError::ModelNotFound { .. }), "{error}");
}

#[test]
fn load_raises_the_thread_once_the_files_are_found_before_the_model_loads() {
    let models = tempfile::tempdir().unwrap();
    let priority = CountingPriority::default();
    let raised = || priority.raised();
    let error = StreamingTransducer::load(models.path(), &priority).unwrap_err();
    assert!(
        matches!(&error, SttError::ModelNotFound { path } if *path == models.path().join(STT_MODEL_ID)),
        "{error}"
    );
    // No model, no raise: the thread stays as it was.
    assert_eq!(raised(), 0);
    // Files that sherpa-onnx refuses: raised before it read them, so
    // before ONNX Runtime would start its threads.
    let dir = models.path().join(STT_MODEL_ID);
    std::fs::create_dir(&dir).unwrap();
    for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
        std::fs::write(dir.join(name), b"not a model").unwrap();
    }
    let error = StreamingTransducer::load(models.path(), &priority).unwrap_err();
    assert!(matches!(error, SttError::Refused { .. }), "{error}");
    assert_eq!(raised(), 1);
}

#[test]
fn a_file_that_is_not_a_model_is_refused_not_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"] {
        std::fs::write(dir.path().join(name), b"not a model").unwrap();
    }
    let files = TransducerFiles::in_dir(dir.path()).unwrap();
    let error = StreamingTransducer::open(&files, &settings()).unwrap_err();
    assert!(matches!(error, SttError::Refused { .. }), "{error}");
}

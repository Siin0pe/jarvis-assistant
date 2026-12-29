//! The integration tests of `jarvis-voice`, in one binary: one module per
//! file of this folder, so Cargo links them once. A new file is declared
//! here.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

mod barge_in;
mod capture;
mod echo;
mod linked_libraries;
mod listen_opened;
mod listening_installed;
mod microphone_level;
mod service;
mod service_question;
mod silero_model;
mod speaker_priority;
mod spoken;
mod support;
mod wake_address;

/// A file of this folder left out of the list above would never run, and a
/// file or a folder with a `main.rs` beside it would be linked on its own.
///
/// The files left in `tests/` are named by `.config/nextest.toml`, which
/// bounds or serializes them by binary.
#[test]
fn every_test_file_is_a_module_of_this_binary() {
    let rust_files = |folder: &Path| -> BTreeSet<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let declared: BTreeSet<String> = include_str!("main.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .chain(["main"])
        .map(str::to_owned)
        .collect();

    assert_eq!(rust_files(&tests.join("it")), declared);
    assert_eq!(
        rust_files(&tests),
        [
            "pocket_model",
            "short_words_model",
            "speaker",
            "speaker_parts",
            "speaker_stop",
            "stt_model",
            "wake_transcript_model",
        ]
        .map(str::to_owned)
        .into()
    );
    let folder_binaries: Vec<_> = fs::read_dir(&tests)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("main.rs").is_file())
        .collect();
    assert_eq!(folder_binaries, [tests.join("it")]);
}

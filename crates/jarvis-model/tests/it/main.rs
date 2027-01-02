//! The integration tests of `jarvis-model`, in one binary: one module per
//! file of this folder, so Cargo links them once. A new file is declared
//! here.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

mod chat;
mod chat_errors;
mod devices;
mod embedder;
mod health_checks;
mod launch_checks;
mod local_model;
mod supervision;
mod supervision_shutdown;
mod support;

/// A file of this folder left out of the list above would never run, and a
/// file or a folder with a `main.rs` beside it would be linked on its own.
///
/// `process` starts itself again as a child process, and `real_server` is
/// the one `.config/nextest.toml` gives a longer time: both stay binaries of
/// their own.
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
        BTreeSet::from(["process".to_owned(), "real_server".to_owned()])
    );
    let folder_binaries: Vec<_> = fs::read_dir(&tests)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("main.rs").is_file())
        .collect();
    assert_eq!(folder_binaries, [tests.join("it")]);
}

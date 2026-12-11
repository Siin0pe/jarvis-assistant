//! The wake word refuses an ONNX Runtime older than the one it needs, when it
//! loads it (JAR-178, JAR-218): a stand-in library, built here, that only
//! reports its version, as Windows ML's 1.17 does.

use std::process::Command;

use jarvis_voice::{OpenWakeWord, WakeError, WakeWordFiles, onnx_runtime_library};

/// The two functions of ONNX Runtime's `OrtApiBase`, in its order. `GetApi`
/// gives nothing: this library runs no model.
const OLD_RUNTIME: &str = r#"
use std::ffi::{c_char, c_void};

#[repr(C)]
pub struct ApiBase {
    get_api: extern "system" fn(u32) -> *const c_void,
    get_version_string: extern "system" fn() -> *const c_char,
}

extern "system" fn get_api(_version: u32) -> *const c_void {
    std::ptr::null()
}

extern "system" fn get_version_string() -> *const c_char {
    c"1.17.1".as_ptr()
}

static BASE: ApiBase = ApiBase { get_api, get_version_string };

#[unsafe(no_mangle)]
pub extern "system" fn OrtGetApiBase() -> *const ApiBase {
    &BASE
}
"#;

#[test]
fn an_old_onnx_runtime_is_refused_when_the_wake_word_loads_it() {
    // A developer's `ORT_DYLIB_PATH` (docs/setup.md) would win over the folder
    // given below: the test then runs again in a process without it.
    if std::env::var_os("ORT_DYLIB_PATH").is_some() {
        let again = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "an_old_onnx_runtime_is_refused_when_the_wake_word_loads_it",
            ])
            .env_remove("ORT_DYLIB_PATH")
            .status()
            .unwrap();
        assert!(again.success(), "{again}");
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("old_runtime.rs");
    std::fs::write(&source, OLD_RUNTIME).unwrap();
    let library = folder.path().join(onnx_runtime_library());
    let built = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "cdylib"])
        .args(["--crate-name", "old_runtime", "-o"])
        .arg(&library)
        .arg(&source)
        .status()
        .unwrap();
    assert!(built.success(), "{built}");

    // Files that are there: the runtime is loaded before any is read.
    let files = WakeWordFiles::in_models(folder.path());
    for path in [&files.melspectrogram, &files.embedding, &files.classifier] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    let error = OpenWakeWord::open_with_runtime_dir(&files, Some(folder.path()))
        .err()
        .unwrap();
    let WakeError::Runtime { path, reason } = error else {
        panic!("{error}");
    };
    assert_eq!(path, library);
    // `ort` writes the refusal (JAR-311): it names the version found and the
    // one required, never a panic.
    assert!(reason.contains("'1.17.1'"), "{reason}");
    assert!(reason.contains("'1.31.x'"), "{reason}");
}

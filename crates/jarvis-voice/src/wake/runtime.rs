//! ONNX Runtime for the wake word, loaded at run time (`ort`'s
//! `load-dynamic`, ADR-0040): sherpa-onnx links its own ONNX Runtime
//! statically (ADR-0025), and a second one linked the same way would clash
//! with it, symbol for symbol.
//!
//! The library is looked for, in this order: the variable `ORT_DYLIB_PATH`,
//! then the folder of the executable (where a Jarvis package puts it), then
//! the system's loader. ONNX Runtime 1.17 or later: `ort` asks for its API
//! version 17 and no newer one.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ort::environment::Environment;

use super::ports::WakeError;

/// The file name of ONNX Runtime's shared library on this system.
pub const ONNX_RUNTIME_LIBRARY: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else {
    "libonnxruntime.so"
};

/// The library to load, from the value of `ORT_DYLIB_PATH` and the folder of
/// the executable.
pub(super) fn library_path(variable: Option<OsString>, exe_dir: Option<&Path>) -> PathBuf {
    if let Some(path) = variable.filter(|path| !path.is_empty()) {
        return PathBuf::from(path);
    }
    match exe_dir.map(|dir| dir.join(ONNX_RUNTIME_LIBRARY)) {
        Some(beside) if beside.is_file() => beside,
        // The name alone: the system's loader looks for it.
        _ => PathBuf::from(ONNX_RUNTIME_LIBRARY),
    }
}

/// Loads ONNX Runtime and builds its environment, once for the whole
/// process, before the first session: without it `ort` would load the
/// library itself on first use and panic when it is missing.
///
/// # Errors
///
/// [`WakeError::Runtime`] when the library is missing or too old, or its
/// environment cannot be built; the same error at every later call.
pub(super) fn environment() -> Result<Environment, WakeError> {
    static LOADED: OnceLock<Result<Environment, (PathBuf, String)>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            let exe = std::env::current_exe().ok();
            let path = library_path(
                std::env::var_os("ORT_DYLIB_PATH"),
                exe.as_deref().and_then(Path::parent),
            );
            let built = ort::init_from(&path)
                .map_err(|error| error.to_string())
                .and_then(|builder| builder.build().map_err(|error| error.to_string()));
            match built {
                Ok(environment) => {
                    tracing::info!(library = %path.display(), "ONNX Runtime loaded for the wake word");
                    Ok(environment)
                }
                Err(reason) => Err((path, reason)),
            }
        })
        .clone()
        .map_err(|(path, reason)| WakeError::Runtime { path, reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_first_then_beside_the_executable_then_the_loader() {
        let dir = tempfile::tempdir().unwrap();
        let variable = Some(OsString::from("/opt/ort/libonnxruntime.so.1.28.2"));
        assert_eq!(
            library_path(variable, Some(dir.path())),
            PathBuf::from("/opt/ort/libonnxruntime.so.1.28.2")
        );
        assert_eq!(
            library_path(Some(OsString::new()), Some(dir.path())),
            PathBuf::from(ONNX_RUNTIME_LIBRARY),
            "an empty variable and nothing beside: the loader looks"
        );
        std::fs::write(dir.path().join(ONNX_RUNTIME_LIBRARY), b"").unwrap();
        assert_eq!(
            library_path(None, Some(dir.path())),
            dir.path().join(ONNX_RUNTIME_LIBRARY)
        );
    }
}

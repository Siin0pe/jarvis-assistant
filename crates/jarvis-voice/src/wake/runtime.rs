//! ONNX Runtime for the wake word, loaded at run time (`ort`'s
//! `load-dynamic`, ADR-0040): sherpa-onnx links its own ONNX Runtime
//! statically (ADR-0025), and a second one linked the same way would clash
//! with it, symbol for symbol.
//!
//! The library is looked for, in this order: the variable `ORT_DYLIB_PATH`
//! when it is set, then the folder of the executable, then the application's
//! resources folder (JAR-178). It is always an absolute path: Windows would
//! otherwise search `C:\Windows\System32\onnxruntime.dll`, the ONNX Runtime
//! 1.17 of Windows ML, too old for the models (JAR-178). The library must
//! be 1.31 or later: Windows ML's 1.17 fails the melspectrogram with
//! « `graph_optimization_level` is not valid », and the app bundles 1.31.0; `ort` reads its version itself and
//! refuses an older one with both versions named, since its `api-31`
//! feature asks for API 31 (`load_dynamic::init`, rc.15), so no `unsafe`
//! call of our own reads it (JAR-311).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ort::environment::Environment;

use super::ports::WakeError;

/// The file name of ONNX Runtime's shared library on this system
/// (`libonnxruntime.so`, `libonnxruntime.dylib`, `onnxruntime.dll`), as `ort`
/// names it.
#[must_use]
pub fn onnx_runtime_library() -> String {
    format!(
        "{}onnxruntime{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    )
}

/// The library to load: an absolute path from `ORT_DYLIB_PATH`, the
/// executable's folder, or the resources folder.
///
/// A relative `ORT_DYLIB_PATH` is resolved against the executable's folder,
/// as `ort` resolves it. Without any of them the result is an error, never
/// the library's name alone: the system's loader would then pick its own.
///
/// # Errors
///
/// The path that should have held the library and why none was chosen.
pub(super) fn library_path(
    variable: Option<OsString>,
    exe_dir: Option<&Path>,
    resource_dir: Option<&Path>,
) -> Result<PathBuf, (PathBuf, String)> {
    if let Some(value) = variable.filter(|value| !value.is_empty()) {
        let path = Path::new(&value);
        let absolute = match (path.is_absolute(), exe_dir) {
            (true, _) => path.to_path_buf(),
            (false, Some(dir)) => dir.join(path),
            (false, None) => {
                return Err((
                    path.to_path_buf(),
                    "ORT_DYLIB_PATH is relative and the executable's folder is unknown".to_owned(),
                ));
            }
        };
        return Ok(absolute);
    }
    let Some(exe_dir) = exe_dir else {
        return Err((
            PathBuf::from(onnx_runtime_library()),
            "the executable's folder is unknown; set ORT_DYLIB_PATH".to_owned(),
        ));
    };
    let first = exe_dir.join(onnx_runtime_library());
    let mut searched = Vec::new();
    for dir in std::iter::once(exe_dir).chain(resource_dir) {
        let candidate = dir.join(onnx_runtime_library());
        if candidate.is_file() {
            return Ok(candidate);
        }
        if !searched.contains(&candidate) {
            searched.push(candidate);
        }
    }
    let looked_in = searched
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    Err((
        first,
        format!("not found; looked for {looked_in}; set ORT_DYLIB_PATH to the library's path"),
    ))
}

/// Loads ONNX Runtime and builds its environment, once for the whole
/// process, before the first session: without it `ort` would load the
/// library itself on first use and panic when it is missing.
///
/// `runtime_dir` is the application's resources folder, when it is not the
/// executable's (JAR-178); the first call's value stays for the process.
///
/// # Errors
///
/// [`WakeError::Runtime`] when the library is missing or older than
/// 1.31, or its environment cannot be built; the same error
/// at every later call.
pub(super) fn environment(runtime_dir: Option<&Path>) -> Result<Environment, WakeError> {
    static LOADED: OnceLock<Result<Environment, (PathBuf, String)>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            let exe = std::env::current_exe();
            let exe_dir = exe.as_deref().ok().and_then(Path::parent);
            let path = match library_path(std::env::var_os("ORT_DYLIB_PATH"), exe_dir, runtime_dir)
            {
                Ok(path) => path,
                Err(failed) => return Err(failed),
            };
            let built = ort::init_from(&path)
                .map_err(|error| error.to_string())
                .and_then(|builder| builder.build().map_err(|error| error.to_string()));
            match built {
                Ok(environment) => {
                    tracing::info!(
                        library = %path.display(),
                        "ONNX Runtime loaded for the wake word"
                    );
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
    fn the_library_name_of_this_system() {
        let expected = if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        };
        assert_eq!(onnx_runtime_library(), expected);
    }

    #[test]
    fn the_library_is_absolute_beside_the_executable_or_in_the_resources() {
        let exe = tempfile::tempdir().unwrap();
        let resources = tempfile::tempdir().unwrap();
        let beside = exe.path().join(onnx_runtime_library());
        std::fs::write(&beside, b"").unwrap();
        let chosen = library_path(None, Some(exe.path()), Some(resources.path())).unwrap();
        assert_eq!(chosen, beside);
        assert!(chosen.is_absolute(), "{chosen:?}");
        std::fs::remove_file(&beside).unwrap();
        let in_resources = resources.path().join(onnx_runtime_library());
        std::fs::write(&in_resources, b"").unwrap();
        let chosen = library_path(None, Some(exe.path()), Some(resources.path())).unwrap();
        assert_eq!(chosen, in_resources, "the resources folder when not beside");
        assert!(chosen.is_absolute(), "{chosen:?}");
    }

    #[test]
    fn a_library_that_is_not_there_is_never_a_bare_name() {
        let exe = tempfile::tempdir().unwrap();
        let (path, reason) = library_path(None, Some(exe.path()), None).unwrap_err();
        assert_eq!(path, exe.path().join(onnx_runtime_library()));
        assert!(path.is_absolute(), "{path:?}");
        assert_ne!(
            path,
            PathBuf::from(onnx_runtime_library()),
            "the name alone lets Windows' loader search System32"
        );
        assert!(reason.contains(&path.display().to_string()), "{reason}");
        assert!(reason.contains("ORT_DYLIB_PATH"), "{reason}");
        assert!(
            library_path(None, None, None).is_err(),
            "no place to search, no bare-name fallback"
        );
    }

    #[test]
    fn the_variable_overrides_the_folders_and_is_made_absolute() {
        let exe = tempfile::tempdir().unwrap();
        let absolute = exe.path().join("ort").join(onnx_runtime_library());
        assert_eq!(
            library_path(
                Some(absolute.clone().into_os_string()),
                Some(exe.path()),
                None
            )
            .unwrap(),
            absolute
        );
        assert_eq!(
            library_path(
                Some(OsString::from("ort/onnxruntime.dll")),
                Some(exe.path()),
                None
            )
            .unwrap(),
            exe.path().join("ort/onnxruntime.dll"),
            "a relative variable is resolved against the executable's folder"
        );
        assert!(
            library_path(Some(OsString::new()), Some(exe.path()), None).is_err(),
            "an empty variable does not fall back to the loader"
        );
    }

    #[test]
    fn ort_refuses_an_onnx_runtime_older_than_1_31_itself() {
        // `ort` refuses a library whose minor version is below the API it
        // asks for (`load_dynamic::init`): `api-31` makes that 1.31, the
        // release the models need (JAR-178, JAR-311).
        assert_eq!(ort::MINOR_VERSION, 31);
    }

    /// Windows' loader searches `System32` for a bare name, where Windows ML
    /// keeps ONNX Runtime 1.17 (JAR-178).
    #[cfg(windows)]
    #[test]
    fn the_library_is_never_taken_from_system32() {
        let folder = tempfile::tempdir().unwrap();
        let beside = folder.path().join(onnx_runtime_library());
        std::fs::write(&beside, b"").unwrap();
        let chosen = library_path(None, Some(folder.path()), None).unwrap();
        assert!(chosen.is_absolute(), "{chosen:?}");
        assert_eq!(chosen.parent(), Some(folder.path()));
        let chosen = chosen.to_string_lossy().to_ascii_lowercase();
        assert!(!chosen.contains(r"windows\system32"), "{chosen}");
    }
}

//! ONNX Runtime for the wake word, loaded at run time (`ort`'s
//! `load-dynamic`, ADR-0040): sherpa-onnx links its own ONNX Runtime
//! statically (ADR-0025), and a second one linked the same way would clash
//! with it, symbol for symbol.
//!
//! The library is looked for, in this order: the variable `ORT_DYLIB_PATH`
//! when it is set, then the folder of the executable, then the application's
//! resources folder (JAR-178). It is always an absolute path: Windows would
//! otherwise search `C:\Windows\System32\onnxruntime.dll`, the ONNX Runtime
//! 1.17 of Windows ML, too old for the models (JAR-178). The version read
//! from the library must be [`REQUIRED_VERSION`] or later.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use libloading::Library;
use ort::environment::Environment;

use super::ports::WakeError;

/// The ONNX Runtime release the wake word's models need (JAR-178): Windows
/// ML's 1.17 fails the melspectrogram with « `graph_optimization_level` is
/// not valid », and the app bundles 1.31.0, Microsoft's release.
pub(super) const REQUIRED_VERSION: (u32, u32) = (1, 31);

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
        searched
            .first()
            .cloned()
            .unwrap_or_else(|| PathBuf::from(onnx_runtime_library())),
        format!("not found; looked for {looked_in}; set ORT_DYLIB_PATH to the library's path"),
    ))
}

/// Whether `version`, ONNX Runtime's own string (`1.17.1`, `1.31.0`), is
/// [`REQUIRED_VERSION`] or later. A string that does not start with
/// `<major>.<minor>` is refused: an unknown version is never accepted.
pub(super) fn version_supported(version: &str) -> bool {
    let mut parts = version.trim().split('.');
    let parsed = parts
        .next()
        .zip(parts.next())
        .and_then(|(major, minor)| Some((major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?)));
    parsed.is_some_and(|found| found >= REQUIRED_VERSION)
}

/// The message of a refused version, naming what was found and what is
/// required.
fn too_old(version: &str) -> String {
    format!(
        "version {version} found, but {}.{} or later is required",
        REQUIRED_VERSION.0, REQUIRED_VERSION.1
    )
}

/// Checks the version ONNX Runtime reported for the library at `path`,
/// before `ort` builds an environment on it.
///
/// # Errors
///
/// The library's path and the version it reported, when it is older than
/// [`REQUIRED_VERSION`].
fn check_version(version: &str, path: &Path) -> Result<(), (PathBuf, String)> {
    if version_supported(version) {
        Ok(())
    } else {
        Err((path.to_path_buf(), too_old(version)))
    }
}

/// The version ONNX Runtime reports for the library at `path`, read before
/// `ort` loads it: an older one must be refused with its version named, not
/// panic later from a session.
#[expect(
    unsafe_code,
    reason = "ONNX Runtime exposes its version only through the C API's `OrtGetApiBase` (JAR-178)"
)]
fn runtime_version(path: &Path) -> Result<String, String> {
    use std::ffi::CStr;
    use std::ptr::NonNull;

    // SAFETY: `path` is absolute and chosen by `library_path`; the handle is
    // used only to read a string, and dropped before `ort` loads its own.
    let library = unsafe { Library::new(path) }
        .map_err(|error| format!("cannot load the library: {error}"))?;
    // SAFETY: the symbol is looked up by name; a library without it fails
    // here, before any call through it.
    let get_base = unsafe {
        library.get::<unsafe extern "system" fn() -> *const ort::sys::OrtApiBase>(b"OrtGetApiBase")
    }
    .map_err(|error| format!("not ONNX Runtime: {error}"))?;
    // SAFETY: `OrtGetApiBase` returns ONNX Runtime's `OrtApiBase` table.
    let base = NonNull::new(unsafe { get_base() }.cast_mut())
        .ok_or_else(|| "OrtGetApiBase returned a null pointer".to_owned())?;
    // SAFETY: the table belongs to the library, held until this function
    // returns, and the string it points to is NUL terminated.
    let text = NonNull::new(unsafe { (base.as_ref().GetVersionString)() }.cast_mut())
        .ok_or_else(|| "ONNX Runtime gave no version string".to_owned())?;
    // SAFETY: as above; the library is still loaded while it is read.
    let version = unsafe { CStr::from_ptr(text.as_ptr()) }
        .to_str()
        .map_err(|error| format!("ONNX Runtime's version is not UTF-8: {error}"))?;
    Ok(version.to_owned())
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
/// [`REQUIRED_VERSION`], or its environment cannot be built; the same error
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
            let version = match runtime_version(&path) {
                Ok(version) => version,
                Err(reason) => return Err((path, reason)),
            };
            check_version(&version, &path)?;
            let built = ort::init_from(&path)
                .map_err(|error| error.to_string())
                .and_then(|builder| builder.build().map_err(|error| error.to_string()));
            match built {
                Ok(environment) => {
                    tracing::info!(
                        library = %path.display(),
                        version = %version,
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
    fn an_onnx_runtime_older_than_1_31_is_refused() {
        let path = PathBuf::from("/opt/ort/libonnxruntime.so");
        let (failed, message) = check_version("1.17.1", &path).unwrap_err();
        assert_eq!(failed, path);
        assert!(message.contains("1.17.1"), "{message}");
        assert!(message.contains("1.31"), "{message}");
        assert!(check_version("1.30.9", &path).is_err());
        assert!(check_version("nonsense", &path).is_err());
        for accepted in ["1.31", "1.31.0", "1.31.2", "1.32.0", "2.0.0"] {
            assert!(check_version(accepted, &path).is_ok(), "{accepted}");
        }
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

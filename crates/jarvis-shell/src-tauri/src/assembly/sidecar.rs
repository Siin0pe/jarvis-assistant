//! Where the llama-server program is (ADR-0022 point 4, JAR-252).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The llama-server program for a given `JARVIS_LLAMA_SERVER` and executable
/// folder: the variable when it is set and not empty, else `llama-server`
/// next to the Jarvis executable. Tauri puts a sidecar there under the name
/// its `externalBin` gives, with the target triple left out: the release
/// stages `binaries/llama-server-x86_64-pc-windows-msvc.exe`, and the
/// installer writes `llama-server.exe` beside `jarvis-shell.exe`, with its
/// DLLs as resources (`.github/scripts/llama-server.mjs`).
pub(super) fn llama_server_in(from_env: Option<&OsStr>, exe_dir: &Path) -> PathBuf {
    match from_env.filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => exe_dir.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installed_jarvis_finds_llama_server_beside_its_executable() {
        let folder = Path::new("installed").join("Jarvis");
        let program = llama_server_in(None, &folder);
        assert_eq!(program.parent(), Some(folder.as_path()));
        let name = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };
        assert_eq!(program.file_name(), Some(OsStr::new(name)));
        // An empty variable is as good as none.
        assert_eq!(llama_server_in(Some(OsStr::new("")), &folder), program);
    }

    #[test]
    fn the_variable_overrides_the_sidecar_for_a_development_build() {
        let program = llama_server_in(
            Some(OsStr::new("build/llama-server")),
            Path::new("installed"),
        );
        assert_eq!(program, PathBuf::from("build/llama-server"));
    }
}

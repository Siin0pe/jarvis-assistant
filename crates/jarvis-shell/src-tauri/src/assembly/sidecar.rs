//! Where the llama-server program is (ADR-0022 point 4).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use anyhow::Context;

/// Environment variable naming the llama-server program, for a development
/// build and for the Linux `AppImage`, which ships none yet (ADR-0070): the
/// Windows installer puts it next to Jarvis, as a Tauri sidecar (spec §6.8).
/// Read in a release build too, for that reason.
pub const LLAMA_SERVER_ENV: &str = "JARVIS_LLAMA_SERVER";

/// The llama-server program: [`LLAMA_SERVER_ENV`] when set and not empty,
/// else `llama-server` next to the Jarvis executable, where Tauri puts a
/// sidecar.
///
/// # Errors
///
/// When the Jarvis executable cannot be located.
pub fn llama_server_program() -> anyhow::Result<PathBuf> {
    let from_env = std::env::var_os(LLAMA_SERVER_ENV);
    Ok(llama_server_in(from_env.as_deref(), &exe_dir()?))
}

/// The folder of the executable, where Tauri puts the sidecars.
pub(crate) fn exe_dir() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot locate the Jarvis executable")?;
    exe.parent()
        .map(Path::to_path_buf)
        .context("the Jarvis executable has no parent folder")
}

/// The llama-server program for a given `JARVIS_LLAMA_SERVER` and executable
/// folder: the variable when it is set and not empty, else `llama-server`
/// next to the Jarvis executable. Tauri puts a sidecar there under the name
/// its `externalBin` gives, with the target triple left out: the release
/// stages `binaries/llama-server-x86_64-pc-windows-msvc.exe`, and the
/// installer writes `llama-server.exe` beside `jarvis-shell.exe`, with its
/// DLLs as resources (`.github/scripts/llama-server.mjs`).
fn llama_server_in(from_env: Option<&OsStr>, exe_dir: &Path) -> PathBuf {
    match from_env.filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => exe_dir.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX)),
    }
}

#[cfg(test)]
mod tests {
    use super::{OsStr, Path, PathBuf, llama_server_in};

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

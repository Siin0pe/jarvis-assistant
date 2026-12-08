//! Which build of Jarvis runs, chosen at launch (JAR-179, ADR-0042).
//!
//! The application is built twice: the default `x86-64` build, which runs on
//! every processor, and an `x86-64-v3` build whose Pocket TTS int8 kernels
//! are compiled in. xn picks those kernels when it is compiled, so one
//! binary cannot offer both. The default build starts, and hands its process
//! over to the `x86-64-v3` build when the processor runs it faster, as
//! [`CpuFeatures::runs_avx2_build`] decides.
//!
//! A processor with AVX but no AVX2, the i5-3470 reference machine, keeps the
//! default build: it speaks in f32 and never runs an AVX2 instruction. The
//! `x86-64-v3` build sits beside this one under the same name and
//! [`AVX2_SUFFIX`] (`Jarvis-avx2.exe`); the packaging puts it there, and a
//! missing one only keeps this build.

use std::path::{Path, PathBuf};

use jarvis_voice::CpuFeatures;

/// The suffix of the `x86-64-v3` build, before the extension.
pub(crate) const AVX2_SUFFIX: &str = "-avx2";

/// The build a launch runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Build {
    /// The build already running.
    This,
    /// The `x86-64-v3` build beside it.
    Avx2,
}

/// Which build to run: the `x86-64-v3` one only from the default build, and
/// only on a processor whose int8 kernels it compiles in. The `x86-64-v3`
/// build never hands over to itself.
#[must_use]
pub(crate) const fn build_to_run(this_has_avx2: bool, cpu: CpuFeatures) -> Build {
    if !this_has_avx2 && cpu.runs_avx2_build() {
        Build::Avx2
    } else {
        Build::This
    }
}

/// The `x86-64-v3` build beside `current`: `Jarvis.exe` becomes
/// `Jarvis-avx2.exe`, and an extensionless `jarvis-shell` becomes
/// `jarvis-shell-avx2`. `None` when `current` has no file name to build on.
#[must_use]
pub(crate) fn avx2_sibling(current: &Path) -> Option<PathBuf> {
    let mut name = current.file_stem()?.to_os_string();
    name.push(AVX2_SUFFIX);
    if let Some(extension) = current.extension() {
        name.push(".");
        name.push(extension);
    }
    Some(current.with_file_name(name))
}

/// The program the user starts: when `running` is the `x86-64-v3` build and
/// its baseline sibling is beside it, that sibling, so the system's start
/// entry runs the CPU choice again at each start (JAR-179). Otherwise
/// `running` itself.
#[must_use]
pub(crate) fn entry_program(running: &Path) -> PathBuf {
    let Some(stem) = running.file_stem().and_then(std::ffi::OsStr::to_str) else {
        return running.to_path_buf();
    };
    let Some(base) = stem.strip_suffix(AVX2_SUFFIX) else {
        return running.to_path_buf();
    };
    let mut name = std::ffi::OsString::from(base);
    if let Some(extension) = running.extension() {
        name.push(".");
        name.push(extension);
    }
    let baseline = running.with_file_name(name);
    if baseline.is_file() {
        baseline
    } else {
        running.to_path_buf()
    }
}

/// Hands this process over to the `x86-64-v3` build when it sits beside this
/// one and the processor runs it faster (JAR-179).
///
/// Called before anything else starts: on Unix the process image is replaced,
/// so the application runs once and no log line is lost; on Windows the child
/// runs to its end, and this process leaves with its exit code. A missing
/// sibling, or one that cannot start, keeps this build, which speaks in f32.
pub(crate) fn relaunch_if_faster() {
    if build_to_run(cfg!(target_feature = "avx2"), CpuFeatures::detect()) != Build::Avx2 {
        return;
    }
    let current = match std::env::current_exe() {
        Ok(current) => current,
        Err(error) => {
            tracing::warn!(error = %error, "the running program's path was not read");
            return;
        }
    };
    let Some(avx2) = avx2_sibling(&current) else {
        return;
    };
    if avx2.is_file() {
        hand_over(&avx2);
    }
}

/// Replaces this process with `program`, or returns when it cannot start so
/// that this build goes on.
#[cfg(unix)]
fn hand_over(program: &Path) {
    use std::os::unix::process::CommandExt as _;

    let error = std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .exec();
    // `exec` only returns on failure.
    tracing::warn!(error = %error, path = %program.display(), "the x86-64-v3 build did not start");
}

/// Runs `program` with this process's arguments, waits for it, and leaves
/// with its exit code; returns when it cannot start so that this build goes
/// on.
#[cfg(windows)]
fn hand_over(program: &Path) {
    match std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .spawn()
    {
        Ok(mut child) => {
            let code = match child.wait() {
                Ok(status) => status.code().unwrap_or(1),
                Err(error) => {
                    tracing::warn!(error = %error, "the x86-64-v3 build's exit was not read");
                    1
                }
            };
            std::process::exit(code);
        }
        Err(error) => {
            tracing::warn!(error = %error, path = %program.display(), "the x86-64-v3 build did not start");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Features given by hand, never read here: the choice must not depend on
    /// the machine running the tests (AGENTS.md).
    fn cpu(avx2: bool, fma: bool) -> CpuFeatures {
        CpuFeatures { avx2, fma }
    }

    #[test]
    fn the_v3_build_runs_only_from_the_baseline_on_avx2_and_fma() {
        assert_eq!(build_to_run(false, cpu(true, true)), Build::Avx2);
        // AVX2 without FMA cannot run xn's kernels, and the v3 build itself
        // needs FMA.
        assert_eq!(build_to_run(false, cpu(true, false)), Build::This);
        assert_eq!(build_to_run(false, cpu(false, true)), Build::This);
        assert_eq!(build_to_run(false, cpu(false, false)), Build::This);
        // The v3 build never hands over to a second copy of itself.
        assert_eq!(build_to_run(true, cpu(true, true)), Build::This);
    }

    #[test]
    fn the_sibling_keeps_the_name_and_the_extension() {
        assert_eq!(
            avx2_sibling(Path::new("/opt/jarvis/Jarvis.exe")),
            Some(PathBuf::from("/opt/jarvis/Jarvis-avx2.exe"))
        );
        assert_eq!(
            avx2_sibling(Path::new("/usr/bin/jarvis-shell")),
            Some(PathBuf::from("/usr/bin/jarvis-shell-avx2"))
        );
        assert_eq!(
            avx2_sibling(Path::new("Jarvis")),
            Some(PathBuf::from("Jarvis-avx2"))
        );
    }

    #[test]
    fn the_start_entry_points_at_the_baseline_build() {
        let dir = tempfile::tempdir().unwrap();
        let baseline = dir.path().join("Jarvis.exe");
        let avx2 = dir.path().join("Jarvis-avx2.exe");
        std::fs::write(&baseline, b"").unwrap();
        std::fs::write(&avx2, b"").unwrap();
        // The v3 build names the default one, so the next start chooses again.
        assert_eq!(entry_program(&avx2), baseline);
        // The default build names itself.
        assert_eq!(entry_program(&baseline), baseline);
        // Without its baseline, the v3 build names itself rather than a path
        // that is not there.
        std::fs::remove_file(&baseline).unwrap();
        assert_eq!(entry_program(&avx2), avx2);
    }
}

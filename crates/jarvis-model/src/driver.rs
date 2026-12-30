//! Why a llama-server that exits while it loads often cannot use the
//! graphics card it ships for (ADR-0070).
//!
//! The release carries the CUDA build of llama-server with the CUDA runtime
//! DLLs it needs, and the Vulkan backend beside it (ADR-0125), so only the
//! graphics driver is the machine's. When CUDA computes with a driver older
//! than the build needs, or without a library, the process exits while it
//! loads. Its exit status and last
//! error line say so only to someone who knows them: this turns the known
//! ones into a sentence for the `down` reason shown in the HUD, so a start
//! never fails in silence.

/// The first Windows driver of the CUDA toolkit the release's build is made
/// with (CUDA 13.5, ADR-0070).
const MIN_DRIVER: &str = "580";

/// Windows status codes of a process the loader could not start:
/// `STATUS_DLL_NOT_FOUND`, `STATUS_INVALID_IMAGE_FORMAT` and
/// `STATUS_DLL_INIT_FAILED`, written as Rust's `ExitStatus` displays them
/// (hexadecimal) or as a decimal code.
const LOADER_STATUS: [&str; 6] = [
    "0xc0000135",
    "3221225781",
    "0xc000007b",
    "3221225595",
    "0xc0000142",
    "3221225794",
];

/// What the last error line of llama-server or the CUDA libraries says when
/// the driver or the card is the cause.
const DRIVER_LINES: [&str; 8] = [
    "cuda driver version is insufficient",
    "no cuda-capable device",
    "cudagetdevicecount",
    "ggml_cuda_init: failed",
    "nvcuda.dll",
    "cudart64",
    "cublas64",
    "cublaslt64",
];

/// A sentence for the user when `status` and `last_error_line` of an exited
/// llama-server are those of a missing or too old NVIDIA driver, else `None`.
/// It never repeats the error line: that goes to the `down` reason only
/// (ADR-0013).
pub(crate) fn driver_hint(status: &str, last_error_line: Option<&str>) -> Option<String> {
    let status = status.to_ascii_lowercase();
    let line = last_error_line.map(str::to_ascii_lowercase);
    let loader = LOADER_STATUS.iter().any(|code| status.contains(code));
    let driver = line
        .as_deref()
        .is_some_and(|line| DRIVER_LINES.iter().any(|known| line.contains(known)));
    (loader || driver).then(|| {
        format!(
            "the NVIDIA graphics driver is missing or too old for this build of llama-server \
             (driver {MIN_DRIVER} or later is needed): update it from nvidia.com/drivers, or \
             choose another graphics card setting in Jarvis's model settings"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{MIN_DRIVER, driver_hint};

    #[test]
    fn the_loader_codes_and_the_driver_lines_are_known() {
        for status in [
            "exit code: 0xc0000135",
            "exit code: 3221225781",
            "exit code: 0XC000007B",
        ] {
            let hint = driver_hint(status, None).expect(status);
            assert!(hint.contains(MIN_DRIVER), "{hint}");
        }
        for line in [
            "CUDA error: CUDA driver version is insufficient for CUDA runtime version",
            "ggml_cuda_init: failed to initialize CUDA",
            "error: no CUDA-capable device is detected",
        ] {
            assert!(driver_hint("exit code: 3", Some(line)).is_some(), "{line}");
        }
    }

    #[test]
    fn any_other_exit_is_not_blamed_on_the_driver() {
        assert_eq!(driver_hint("exit code: 3", None), None);
        assert_eq!(
            driver_hint("exit code: 1", Some("error: model file is corrupt")),
            None
        );
        assert_eq!(
            driver_hint("exit code: 0xc0000005", Some("out of memory")),
            None
        );
    }

    #[test]
    fn the_hint_holds_no_line_of_llama_server() {
        let hint = driver_hint(
            "exit code: 3",
            Some("CUDA driver version is insufficient: secret"),
        );
        assert!(!hint.expect("a hint").contains("secret"));
    }
}

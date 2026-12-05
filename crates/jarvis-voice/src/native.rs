//! Versions of the native libraries the crate is linked with.

/// Versions of the native sherpa-onnx library and of the ONNX Runtime inside
/// it, as the linked code reports them (not as Cargo expects them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NativeVersions {
    /// Version of the sherpa-onnx C library, such as `2.0.3`.
    pub sherpa_onnx: &'static str,
    /// Version of the ONNX Runtime built into it, such as `1.28.2`.
    pub onnxruntime: &'static str,
}

/// Returns the versions of the linked native libraries.
///
/// The libraries come from `SHERPA_ONNX_LIB_DIR` when it is set, and the
/// `sherpa-onnx-sys` build script does not check their version against its
/// own: this is how to see what was really linked.
#[must_use]
pub fn native_versions() -> NativeVersions {
    NativeVersions {
        sherpa_onnx: sherpa_onnx::version(),
        onnxruntime: sherpa_onnx::onnxruntime_version(),
    }
}

#[cfg(test)]
mod tests {
    use super::native_versions;

    /// The version of `sherpa-onnx-sys` that `Cargo.lock` holds.
    fn locked_sys_version() -> String {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
        let lock: toml::Table = std::fs::read_to_string(path)
            .expect("Cargo.lock is readable")
            .parse()
            .expect("Cargo.lock is TOML");
        let packages = lock["package"]
            .as_array()
            .expect("Cargo.lock lists packages");
        let sys = packages
            .iter()
            .find(|package| package["name"].as_str() == Some("sherpa-onnx-sys"))
            .expect("Cargo.lock holds sherpa-onnx-sys");
        sys["version"]
            .as_str()
            .expect("a version string")
            .to_owned()
    }

    /// Libraries given by `SHERPA_ONNX_LIB_DIR` link whatever their version:
    /// a directory left from an older release must fail here, not later in
    /// a model that the old code reads differently.
    #[test]
    fn linked_library_is_the_locked_release() {
        assert_eq!(native_versions().sherpa_onnx, locked_sys_version());
    }

    #[test]
    fn onnxruntime_reports_a_version() {
        let version = native_versions().onnxruntime;
        assert!(
            version.split('.').count() == 3
                && version.split('.').all(|part| part.parse::<u32>().is_ok()),
            "unexpected ONNX Runtime version {version:?}"
        );
    }
}

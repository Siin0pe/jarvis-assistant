//! The native libraries linked into the crate are the release Cargo expects.
//!
//! `sherpa-onnx-sys`'s build script links whatever `SHERPA_ONNX_LIB_DIR`
//! holds, without checking its version (ADR-0025): a folder left from an older
//! release must fail here, not later in a model the old code reads differently.

/// The version of `sherpa-onnx-sys` that `Cargo.lock` holds.
#[expect(clippy::expect_used, reason = "test helper")]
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

#[test]
fn linked_library_is_the_locked_release() {
    assert_eq!(sherpa_onnx::version(), locked_sys_version());
}

/// The ONNX Runtime inside sherpa-onnx 2.0.3: changes with a sherpa-onnx
/// release, like the digests of `.github/scripts/sherpa-onnx.mjs`.
#[test]
fn onnxruntime_is_the_one_of_the_release() {
    assert_eq!(sherpa_onnx::onnxruntime_version(), "1.28.2");
}

//! Links one C runtime on Windows (ADR-0025).
//!
//! The static sherpa-onnx libraries for Windows are built with the static C
//! runtime (`MT-Release`, the only Windows build `sherpa-onnx-sys` downloads),
//! Rust with the dynamic one: the linker warned LNK4098 (`LIBCMT` conflicts
//! with use of other libs) and asks for `/NODEFAULTLIB:libcmt`, so that the
//! dynamic runtime serves both. Only for this package's binaries (its tests):
//! given to every binary of the workspace through `.cargo/config.toml`, it left
//! `__chkstk` unresolved in `jarvis-shell`, which does not link sherpa-onnx.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg=/NODEFAULTLIB:libcmt");
    }
}

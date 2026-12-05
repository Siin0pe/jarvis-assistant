//! Build checks for the static sherpa-onnx libraries (ADR-0025).

fn main() -> Result<(), String> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=CI");
    println!("cargo::rerun-if-env-changed=SHERPA_ONNX_LIB_DIR");

    // In CI the libraries come checked by SHA-256 from the action
    // `.github/actions/sherpa-onnx`. Without it, `sherpa-onnx-sys` downloads
    // unchecked ones into `target/`, where rust-cache would leave an empty
    // `lib/` folder for the next run.
    if std::env::var_os("CI").is_some() && std::env::var_os("SHERPA_ONNX_LIB_DIR").is_none() {
        return Err("CI builds jarvis-voice with SHERPA_ONNX_LIB_DIR: run the action .github/actions/sherpa-onnx first".to_owned());
    }

    // The Windows libraries that `sherpa-onnx-sys` downloads itself use the
    // static C runtime (`MT`), Rust the dynamic one: the linker warned LNK4098
    // and asks for /NODEFAULTLIB:libcmt. CI links the `MD` libraries, where
    // the argument changes nothing. It reaches only this package's binaries.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg=/NODEFAULTLIB:libcmt");
    }
    Ok(())
}

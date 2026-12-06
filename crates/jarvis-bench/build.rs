//! Link argument for the static sherpa-onnx libraries (ADR-0025), which
//! `jarvis-voice` brings into the bench's binaries.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // The Windows libraries that `sherpa-onnx-sys` downloads itself use the
    // static C runtime (`MT`), Rust the dynamic one: the linker warns LNK4098
    // and asks for /NODEFAULTLIB:libcmt. `jarvis-voice`'s build script gives
    // it to its own binaries only. CI links the `MD` libraries, where the
    // argument changes nothing.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg=/NODEFAULTLIB:libcmt");
    }
}

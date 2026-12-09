//! The test plugin `jarvis-echo` as a program of this package, so that the
//! end-to-end plugin test (`tests/plugins.rs`) finds it built (JAR-175).

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    jarvis_echo::serve().await
}

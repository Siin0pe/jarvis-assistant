//! `jarvis-echo`'s program: the test plugin on standard input and output.

#![forbid(unsafe_code)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    jarvis_echo::serve().await
}

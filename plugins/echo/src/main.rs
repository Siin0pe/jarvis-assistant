//! `jarvis-echo`'s program: the test plugin on standard input and output.

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    jarvis_echo::serve().await
}

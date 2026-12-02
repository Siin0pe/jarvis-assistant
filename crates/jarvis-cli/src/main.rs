//! `jarvis` CLI. The named pipe client arrives with JAR-11.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tracing::info!(
        protocol = jarvis_protocol::PROTOCOL_VERSION,
        "jarvis {}",
        env!("CARGO_PKG_VERSION")
    );
    Ok(())
}

//! Tauri build script: generates the context and capability schemas, and
//! the permissions of the app's commands: `command`, `subscribe`,
//! `feed_ack` and `save_image`. Without an app manifest every command of the
//! app would be open to every window; with it, only the capabilities that
//! grant `allow-<command>` reach it.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "command",
            "subscribe",
            "feed_ack",
            "save_image",
        ]),
    ))?;
    Ok(())
}

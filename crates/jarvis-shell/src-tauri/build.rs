//! Tauri build script: generates the context and capability schemas, and
//! the permission of the app's one command, `command` (JAR-138): without an
//! app manifest every command of the app would be open to every window;
//! with it, only the capabilities that grant `allow-command` reach it.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["command"])),
    )?;
    Ok(())
}

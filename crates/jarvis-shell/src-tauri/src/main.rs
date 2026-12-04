//! Jarvis HUD entry point.

// Prevents an extra console window on Windows in release. DO NOT REMOVE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    let code = jarvis_shell_lib::run()?;
    std::process::exit(code);
}

//! Jarvis HUD entry point.

// Prevents an extra console window on Windows in release. DO NOT REMOVE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    match jarvis_shell_lib::run() {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            // Without a console, the error printed by `main` is lost.
            jarvis_shell_lib::show_start_failure(&err);
            Err(err)
        }
    }
}

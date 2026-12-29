//! `jarvis-weather`, the weather plugin's MCP server on stdio.

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_plugin_kit::serve_stdio;
use jarvis_weather::{Config, WeatherServer};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // The host sets it from the plugin's settings, and does not start the
    // plugin while it is empty.
    let city = std::env::var("JARVIS_SETTING_CITY").unwrap_or_default();
    serve_stdio(
        env!("CARGO_BIN_NAME"),
        WeatherServer::new(&city, Config::default()),
    )
    .await
}

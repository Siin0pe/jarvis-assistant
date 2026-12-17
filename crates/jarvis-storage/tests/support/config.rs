//! The `config.toml` fixtures the settings-record tests share.

use std::path::Path;

use jarvis_protocol::{CoreSettings, Lang};

/// A `config.toml` with a comment above each of its two settings.
pub(crate) const WRITTEN: &str = "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n\
                           # Quick to give up.\nidleTimeoutMs = 5000\n";

/// The settings as [`WRITTEN`] reads.
pub(crate) fn recorded() -> CoreSettings {
    CoreSettings {
        language: Lang::En,
        idle_timeout_ms: jarvis_protocol::Millis::new(5_000),
        ..CoreSettings::default()
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: a file the test wrote must read back"
)]
pub(crate) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

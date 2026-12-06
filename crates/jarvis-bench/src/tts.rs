//! Speech synthesis bench (JAR-86): answers of several sentences go through
//! the real sentence queue ([`jarvis_voice::Speaker`]) to an output that
//! plays in real time.
//!
//! - [`answers`]: the answers spoken, sentence by sentence.
//! - [`measure`]: the time to the first sound, the gaps between sentences
//!   and each synthesis's real-time factor.
//! - [`sherpa`]: Kyutai's Pocket TTS and Supertone's Supertonic 3 through
//!   sherpa-onnx, behind [`jarvis_voice::TtsEngine`].
//! - [`fake`]: a voice of known cost, to check the bench without a model.
//! - [`report`]: the report, in JSON and Markdown.

pub mod answers;
pub mod fake;
pub mod kyutai;
pub mod measure;
mod playback;
pub mod report;
pub mod sherpa;

/// Parses a language of the command line, `fr` or `en`.
///
/// # Errors
///
/// The message for any other text.
pub fn parse_lang(text: &str) -> Result<jarvis_protocol::Lang, String> {
    match text {
        "fr" => Ok(jarvis_protocol::Lang::Fr),
        "en" => Ok(jarvis_protocol::Lang::En),
        other => Err(format!("unknown language {other}")),
    }
}

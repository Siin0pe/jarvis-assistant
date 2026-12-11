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
    jarvis_protocol::Lang::from_code(text).ok_or_else(|| format!("unknown language {text}"))
}

#[cfg(test)]
mod tests {
    use super::parse_lang;
    use jarvis_protocol::Lang;

    #[test]
    fn a_language_code_is_read_by_the_protocol() {
        assert_eq!(parse_lang("fr"), Ok(Lang::Fr));
        assert_eq!(parse_lang("en"), Ok(Lang::En));
        assert_eq!(parse_lang("de"), Err("unknown language de".to_owned()));
    }
}

//! What a search found.

/// One page the engine found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// Its title, as the engine shows it.
    pub title: String,
    /// Its address, the redirect decoded.
    pub url: String,
    /// The snippet under it, when the engine gives one.
    pub snippet: String,
}

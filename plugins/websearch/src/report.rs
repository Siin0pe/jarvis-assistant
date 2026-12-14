//! What a search found: the engine that answered and its results.

use crate::SearchFailure;

/// One page an engine found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// Its title, as the engine shows it.
    pub title: String,
    /// Its address, the redirect decoded.
    pub url: String,
    /// The snippet under it, when the engine gives one.
    pub snippet: String,
}

/// The engine that gave a search's results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEngine {
    /// `DuckDuckGo`'s HTML endpoint, the first one asked.
    DuckDuckGo,
    /// Wikipedia's search, asked when `DuckDuckGo` gives nothing.
    Wikipedia,
}

impl SearchEngine {
    /// The engine's name, as the model reads it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Wikipedia => "Wikipedia",
        }
    }
}

/// What a search found: the first page of results of one engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReport {
    /// The engine that answered.
    pub engine: SearchEngine,
    /// The results, in the engine's order, one address once.
    pub hits: Vec<SearchHit>,
    /// Why `DuckDuckGo` gave nothing, when the fallback answered.
    pub refused: Option<SearchFailure>,
}

impl SearchReport {
    /// Whether the engine found nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

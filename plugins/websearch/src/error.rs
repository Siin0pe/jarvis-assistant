//! What can go wrong while searching or reading.

use crate::config::MAX_QUERY_CHARS;

/// A search or a page read that did not happen.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The compiled-in search address is not a URL.
    #[error("the search address is not valid")]
    BadEndpoint(#[source] url::ParseError),
    /// The page address the model gave is not a URL.
    #[error("the page address is not valid")]
    BadUrl(#[source] url::ParseError),
    /// The address is not `http` or `https`.
    #[error("only http and https addresses can be read")]
    UnsupportedScheme,
    /// The address is on this machine or a private network.
    #[error("the address is on this machine or a private network")]
    PrivateAddress,
    /// `DuckDuckGo` answered with its anomaly challenge or a rate limit.
    #[error("the search engine blocked the request (HTTP {status})")]
    Blocked {
        /// The status it answered with.
        status: u16,
    },
    /// Another non-success status.
    #[error("the server answered HTTP {0}")]
    Status(
        /// The status it answered with.
        u16,
    ),
    /// The request could not be sent or its body read.
    #[error("the network request failed: {0}")]
    Request(#[from] reqwest::Error),
    /// The response is not an HTML or a plain-text page.
    #[error("the page is not an HTML or text page ({0})")]
    UnsupportedContent(String),
    /// The API's answer is not JSON.
    #[error("the answer is not JSON: {0}")]
    NotJson(#[source] serde_json::Error),
    /// The API's answer is past the page limit, so it cannot be parsed.
    #[error("the answer is too long")]
    AnswerTooLong,
    /// The page has no article text to give.
    #[error("the page has no readable text")]
    NoText,
    /// The page could not be cleaned by the readability parser.
    #[error("the page could not be read: {0}")]
    Clean(String),
    /// The query is empty.
    #[error("the search query is empty")]
    EmptyQuery,
    /// The query is past the call rule's longest request.
    #[error("the query is longer than {MAX_QUERY_CHARS} characters")]
    QueryTooLong,
    /// The search API's answer is not the JSON it documents.
    #[error("the search answer could not be read: {0}")]
    BadAnswer(String),
    /// No time is left in the search's budget for another request.
    #[error("the search ran out of time")]
    OutOfTime,
    /// Neither engine gave results.
    #[error("the search could not be done: {first}; the fallback: {fallback}")]
    Unavailable {
        /// Why `DuckDuckGo` gave none.
        first: SearchFailure,
        /// Why the fallback gave none.
        fallback: SearchFailure,
    },
}

impl Error {
    /// What kind of failure this is, for the sentence the model reads.
    #[must_use]
    pub fn search_failure(&self) -> SearchFailure {
        match self {
            Self::Blocked { .. } => SearchFailure::Blocked,
            Self::OutOfTime => SearchFailure::Slow,
            Self::Request(error) => request_failure(error),
            Self::Status(status) => SearchFailure::Status(*status),
            Self::Unavailable { first, .. } => *first,
            _ => SearchFailure::Unreadable,
        }
    }
}

/// What kind of failure a request that could not be sent or read is.
fn request_failure(error: &reqwest::Error) -> SearchFailure {
    if error.is_timeout() {
        SearchFailure::Slow
    } else if error.is_connect() {
        SearchFailure::Unreachable
    } else {
        SearchFailure::Unreadable
    }
}

/// Why an engine gave no results, in the few kinds the model is told about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SearchFailure {
    /// The engine took the search for automated traffic and refused it.
    #[error("the engine refused the search as automated traffic")]
    Blocked,
    /// The engine did not answer in time.
    #[error("the engine did not answer in time")]
    Slow,
    /// The engine could not be reached at all.
    #[error("the engine could not be reached")]
    Unreachable,
    /// The engine answered with an error status.
    #[error("the engine answered HTTP {0}")]
    Status(
        /// The status it answered with.
        u16,
    ),
    /// The engine's answer could not be read.
    #[error("the engine's answer could not be read")]
    Unreadable,
}

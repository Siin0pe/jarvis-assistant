//! What can go wrong while searching or reading (JAR-24).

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
}

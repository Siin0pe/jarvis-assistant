//! What the plugin reaches and how much it reads (JAR-24).

use std::time::Duration;

use url::Url;

use crate::Error;

/// The page the search is sent to: `DuckDuckGo`'s HTML endpoint, the one
/// `ddgs` posts to, with no API key.
pub(crate) const SEARCH_ENDPOINT: &str = "https://html.duckduckgo.com/html/";

/// The page a refused search offers to open in the browser.
pub(crate) const BROWSER_SEARCH_ENDPOINT: &str = "https://duckduckgo.com/";

/// The browser the HTML endpoint accepts (a client it does not take for a
/// browser is answered with its anomaly challenge). The version is the one
/// the search comparison of 2026-12-08 used; a stale one is still a browser.
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// The 30 s a tool gets (spec §6.2): the whole request, body included.
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

/// The most a page may weigh before it is cut (proposed, JAR-24): about 70
/// times the median HTML document of the HTTP Archive, so only a runaway or
/// an embedded-data page reaches it.
pub const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// The most cleaned text one page gives (proposed, JAR-24): the whole
/// 32,768-token context at the core's one token per three bytes (JAR-201);
/// the core cuts a tool result to half of it, so a longer text would only be
/// cut there.
pub const MAX_TEXT_BYTES: usize = 96 * 1024;

/// The longest query the tool takes (JAR-24): the call rule's longest
/// request, 400 characters (JAR-95).
pub const MAX_QUERY_CHARS: usize = 400;

/// How many results a search returns: the first page `DuckDuckGo`'s HTML
/// endpoint gives (proposed, JAR-24), as `ddgs` asks for.
pub(crate) const MAX_RESULTS: usize = 10;

/// How many redirects a page may follow, `reqwest`'s default.
pub(crate) const MAX_REDIRECTS: usize = 10;

/// What the plugin reaches, how long it waits and how much it keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Where the search is posted.
    pub search_endpoint: Url,
    /// The `User-Agent` of every request.
    pub user_agent: String,
    /// The timeout of one request, body included.
    pub timeout: Duration,
    /// The most a page may weigh before it is cut.
    pub max_page_bytes: usize,
    /// The most cleaned text one page gives.
    pub max_text_bytes: usize,
    /// Whether a page on this machine or a private network may be read.
    /// Off in the application: a page from outside may not make the model
    /// read a router or a local service (indirect prompt injection); only a
    /// test, whose fake server listens on loopback, turns it on.
    pub allow_private_addresses: bool,
}

impl Config {
    /// The application's configuration: `DuckDuckGo`'s HTML page, a browser
    /// user agent and the limits above.
    ///
    /// # Errors
    ///
    /// [`Error::BadEndpoint`] if the compiled-in search address is not a
    /// valid URL (it is, so this only reports a broken build).
    pub fn duckduckgo() -> Result<Self, Error> {
        Ok(Self {
            search_endpoint: Url::parse(SEARCH_ENDPOINT).map_err(Error::BadEndpoint)?,
            user_agent: USER_AGENT.to_owned(),
            timeout: TOOL_TIMEOUT,
            max_page_bytes: MAX_PAGE_BYTES,
            max_text_bytes: MAX_TEXT_BYTES,
            allow_private_addresses: false,
        })
    }

    /// The same configuration, allowed to read the fake server a test runs
    /// on loopback. The application never calls this.
    #[doc(hidden)]
    #[must_use]
    pub fn with_private_addresses_for_tests(mut self) -> Self {
        self.allow_private_addresses = true;
        self
    }
}

/// The search page `query` opens in the browser, its words encoded.
#[must_use]
pub fn browser_search_url(query: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", query)
        .finish();
    format!("{BROWSER_SEARCH_ENDPOINT}?{query}")
}

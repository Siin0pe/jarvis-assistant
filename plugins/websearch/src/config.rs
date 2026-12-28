//! What the plugin reaches and how much it reads.

use std::time::Duration;

use jarvis_protocol::Lang;
use url::Url;

use crate::Error;

/// The page the search is sent to: `DuckDuckGo`'s HTML endpoint, the one
/// `ddgs` posts to, with no API key.
pub(crate) const SEARCH_ENDPOINT: &str = "https://html.duckduckgo.com/html/";

/// The French search API asked when `DuckDuckGo` refuses: French Wikipedia's
/// `MediaWiki` API, open to programs with no key under the Wikimedia API
/// access policy, which asks for a `User-Agent` naming the client and a
/// contact URL ([`FALLBACK_USER_AGENT`]).
pub(crate) const FALLBACK_ENDPOINT_FR: &str = "https://fr.wikipedia.org/w/api.php";

/// The English search API asked when `DuckDuckGo` refuses: English Wikipedia's
/// `MediaWiki` API.
pub(crate) const FALLBACK_ENDPOINT_EN: &str = "https://en.wikipedia.org/w/api.php";

/// The `User-Agent` of a request to the fallback: the client, its version
/// and its repository, as the Wikimedia User-Agent policy asks.
pub(crate) const FALLBACK_USER_AGENT: &str = concat!(
    "Jarvis/",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("CARGO_PKG_REPOSITORY"),
    ") jarvis-websearch"
);

/// The `Accept-Language` header sent to `DuckDuckGo`'s HTML endpoint for
/// `lang`, as a browser sends it.
pub(crate) const fn accept_language(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "fr-FR,fr;q=0.9,en;q=0.8",
        Lang::En => "en-US,en;q=0.9",
    }
}

/// The page a refused search offers to open in the browser.
pub(crate) const BROWSER_SEARCH_ENDPOINT: &str = "https://duckduckgo.com/";

/// The browser the HTML endpoint accepts (a client it does not take for a
/// browser is answered with its anomaly challenge). A stale version is
/// still a browser.
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// The 30 s a tool gets (spec §6.2): the whole request, body included.
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest one search request may take (proposed): about 13 times
/// the 0.6 s the HTML endpoint took on a home connection, so that two tries
/// of `DuckDuckGo`, the pause between them and the fallback fit together in
/// the tool's 30 s.
pub(crate) const SEARCH_REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

/// The least time between two requests to `DuckDuckGo`, a second try
/// included (proposed): the HTML endpoint answered three searches sent
/// within 2 s and refused the fourth with its challenge for minutes, so
/// searches are spaced rather than sent in a burst.
pub(crate) const SEARCH_INTERVAL: Duration = Duration::from_secs(2);

/// The most a whole search may take, retries and fallback included
/// (proposed): the tool's 30 s less a margin for the reply to reach the core.
pub(crate) const SEARCH_BUDGET: Duration = Duration::from_secs(27);

/// The most a page may weigh before it is cut (proposed): about 70
/// times the median HTML document of the HTTP Archive, so only a runaway or
/// an embedded-data page reaches it.
pub const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// The most cleaned text one page gives (proposed): the whole
/// 32,768-token context at the core's one token per three bytes;
/// the core cuts a tool result to half of it, so a longer text would only be
/// cut there.
pub const MAX_TEXT_BYTES: usize = 96 * 1024;

/// The longest query the tool takes: the call rule's longest
/// request, 400 characters.
pub const MAX_QUERY_CHARS: usize = 400;

/// How many results a search returns: the first page `DuckDuckGo`'s HTML
/// endpoint gives (proposed), as `ddgs` asks for.
pub(crate) const MAX_RESULTS: usize = 10;

/// How many redirects a page may follow, `reqwest`'s default.
pub(crate) const MAX_REDIRECTS: usize = 10;

/// What the plugin reaches, how long it waits and how much it keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Where the search is posted.
    pub search_endpoint: Url,
    /// The French search API asked when the first engine refuses or fails.
    pub fallback_endpoint_fr: Url,
    /// The English search API asked when the first engine refuses or fails.
    pub fallback_endpoint_en: Url,
    /// The `User-Agent` of every request.
    pub user_agent: String,
    /// The timeout of one page read, body included.
    pub timeout: Duration,
    /// The timeout of one search request, body included.
    pub search_timeout: Duration,
    /// The least time between two requests to the first engine, a second
    /// try included.
    pub search_interval: Duration,
    /// The most a whole search may take, retries and fallback included.
    pub search_budget: Duration,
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
    /// The application's configuration: `DuckDuckGo`'s HTML page, French and
    /// English Wikipedia as its fallback, a browser user agent and the limits
    /// above.
    ///
    /// # Errors
    ///
    /// [`Error::BadEndpoint`] if a compiled-in search address is not a
    /// valid URL (it is, so this only reports a broken build).
    pub fn duckduckgo() -> Result<Self, Error> {
        Ok(Self {
            search_endpoint: Url::parse(SEARCH_ENDPOINT).map_err(Error::BadEndpoint)?,
            fallback_endpoint_fr: Url::parse(FALLBACK_ENDPOINT_FR).map_err(Error::BadEndpoint)?,
            fallback_endpoint_en: Url::parse(FALLBACK_ENDPOINT_EN).map_err(Error::BadEndpoint)?,
            user_agent: USER_AGENT.to_owned(),
            timeout: TOOL_TIMEOUT,
            search_timeout: SEARCH_REQUEST_TIMEOUT,
            search_interval: SEARCH_INTERVAL,
            search_budget: SEARCH_BUDGET,
            max_page_bytes: MAX_PAGE_BYTES,
            max_text_bytes: MAX_TEXT_BYTES,
            allow_private_addresses: false,
        })
    }

    /// The fallback search API for `lang`.
    #[must_use]
    pub const fn fallback_endpoint(&self, lang: Lang) -> &Url {
        match lang {
            Lang::Fr => &self.fallback_endpoint_fr,
            Lang::En => &self.fallback_endpoint_en,
        }
    }

    /// Replaces the fallback search API for every language with `endpoint`.
    pub fn set_fallback_endpoint(&mut self, endpoint: Url) {
        self.fallback_endpoint_fr = endpoint.clone();
        self.fallback_endpoint_en = endpoint;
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

#[cfg(test)]
mod tests {
    use jarvis_protocol::Lang;
    use url::Url;

    use super::{Config, accept_language};

    #[test]
    fn wikipedia_fallback_and_accept_language_follow_the_language() {
        let mut config = Config::duckduckgo().unwrap();
        assert_eq!(
            config.fallback_endpoint(Lang::Fr).as_str(),
            "https://fr.wikipedia.org/w/api.php"
        );
        assert_eq!(
            config.fallback_endpoint(Lang::En).as_str(),
            "https://en.wikipedia.org/w/api.php"
        );
        assert_eq!(accept_language(Lang::Fr), "fr-FR,fr;q=0.9,en;q=0.8");
        assert_eq!(accept_language(Lang::En), "en-US,en;q=0.9");

        let custom = Url::parse("http://127.0.0.1:9/w/api.php").unwrap();
        config.set_fallback_endpoint(custom.clone());
        assert_eq!(config.fallback_endpoint(Lang::Fr), &custom);
        assert_eq!(config.fallback_endpoint(Lang::En), &custom);
    }
}

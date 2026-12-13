//! `websearch.search`: `DuckDuckGo` first, spaced and tried twice, then
//! Wikipedia when it refuses, all within the tool's time.

use std::time::Duration;

use parking_lot::Mutex;
use tokio::time::Instant;

use crate::config::MAX_QUERY_CHARS;
use crate::{Error, SearchFailure, WebSearch, duckduckgo, wikipedia};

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

/// The least time between two requests to the first engine, shared by every
/// search of the plugin: each request takes the next free slot.
#[derive(Debug)]
pub(crate) struct Pace {
    interval: Duration,
    /// The first instant the next request may leave; `None` before the first.
    next: Mutex<Option<Instant>>,
}

impl Pace {
    pub(crate) fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Mutex::new(None),
        }
    }

    /// The instant a request may leave, taken when it is no later than
    /// `limit`; `None`, and nothing taken, when the next free slot is later.
    fn take_before(&self, limit: Instant) -> Option<Instant> {
        let now = Instant::now();
        let mut next = self.next.lock();
        let slot = next.map_or(now, |free| free.max(now));
        if slot > limit {
            return None;
        }
        *next = Some(slot + self.interval);
        Some(slot)
    }
}

impl WebSearch {
    /// Searches `query`: `DuckDuckGo`'s HTML endpoint, tried a second time
    /// after a refusal or a failure, then Wikipedia when both tries fail, the
    /// whole within the configured budget.
    ///
    /// # Errors
    ///
    /// [`Error::EmptyQuery`] or [`Error::QueryTooLong`] before any request;
    /// [`Error::Unavailable`] when neither engine gives an answer, with why.
    pub async fn search(&self, query: &str) -> Result<SearchReport, Error> {
        let query = query.trim();
        if query.is_empty() {
            return Err(Error::EmptyQuery);
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(Error::QueryTooLong);
        }
        let deadline = Instant::now() + self.config.search_budget;
        // The first engine leaves one request's time to the fallback.
        let first_deadline = deadline
            .checked_sub(self.config.search_timeout)
            .unwrap_or_else(Instant::now);
        let first = match self.duckduckgo(query, first_deadline).await {
            Ok(hits) => {
                return Ok(SearchReport {
                    engine: SearchEngine::DuckDuckGo,
                    hits,
                    refused: None,
                });
            }
            Err(error) => error.search_failure(),
        };
        match self.wikipedia(query, deadline).await {
            Ok(hits) => Ok(SearchReport {
                engine: SearchEngine::Wikipedia,
                hits,
                refused: Some(first),
            }),
            Err(error) => Err(Error::Unavailable {
                first,
                fallback: error.search_failure(),
            }),
        }
    }

    /// `DuckDuckGo`, tried a second time when the first try fails; the
    /// second try's error is the one kept, the latest word of the engine.
    async fn duckduckgo(&self, query: &str, deadline: Instant) -> Result<Vec<SearchHit>, Error> {
        match self.duckduckgo_once(query, deadline).await {
            Ok(hits) => Ok(hits),
            Err(Error::OutOfTime) => Err(Error::OutOfTime),
            Err(first) => match self.duckduckgo_once(query, deadline).await {
                Err(Error::OutOfTime) => Err(first),
                second => second,
            },
        }
    }

    /// One request to `DuckDuckGo`, sent at its slot of the pace.
    async fn duckduckgo_once(
        &self,
        query: &str,
        deadline: Instant,
    ) -> Result<Vec<SearchHit>, Error> {
        let slot = self.pace.take_before(deadline).ok_or(Error::OutOfTime)?;
        tokio::time::sleep_until(slot).await;
        let timeout = self.request_timeout(deadline)?;
        duckduckgo::search(
            &self.client,
            &self.config.search_endpoint,
            query,
            timeout,
            self.config.max_page_bytes,
        )
        .await
    }

    /// One request to the fallback.
    async fn wikipedia(&self, query: &str, deadline: Instant) -> Result<Vec<SearchHit>, Error> {
        let timeout = self.request_timeout(deadline)?;
        wikipedia::search(
            &self.client,
            &self.config.fallback_endpoint,
            query,
            timeout,
            self.config.max_page_bytes,
        )
        .await
    }

    /// The timeout of a request sent now: one request's time, cut to what is
    /// left before `deadline`.
    fn request_timeout(&self, deadline: Instant) -> Result<Duration, Error> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Error::OutOfTime);
        }
        Ok(left.min(self.config.search_timeout))
    }
}

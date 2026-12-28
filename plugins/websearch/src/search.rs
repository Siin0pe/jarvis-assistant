//! `websearch.search`: `DuckDuckGo` first, spaced and tried twice, then
//! Wikipedia when it refuses, all within the tool's time.

use std::time::Duration;

use jarvis_protocol::Lang;
use tokio::time::Instant;

use crate::config::MAX_QUERY_CHARS;
use crate::report::{SearchEngine, SearchHit, SearchReport};
use crate::{Error, WebSearch, duckduckgo, wikipedia};

impl WebSearch {
    /// Searches `query` in `lang`: `DuckDuckGo`'s HTML endpoint, tried a
    /// second time after a refusal or a failure, then Wikipedia when both
    /// tries fail, the whole within the configured budget.
    ///
    /// # Errors
    ///
    /// [`Error::EmptyQuery`] or [`Error::QueryTooLong`] before any request;
    /// [`Error::Unavailable`] when neither engine gives an answer, with why.
    pub async fn search(&self, query: &str, lang: Lang) -> Result<SearchReport, Error> {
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
        let first = match self.duckduckgo(query, lang, first_deadline).await {
            Ok(hits) => {
                return Ok(SearchReport {
                    engine: SearchEngine::DuckDuckGo,
                    hits,
                    refused: None,
                });
            }
            Err(error) => error.search_failure(),
        };
        match self.wikipedia(query, lang, deadline).await {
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
    async fn duckduckgo(
        &self,
        query: &str,
        lang: Lang,
        deadline: Instant,
    ) -> Result<Vec<SearchHit>, Error> {
        match self.duckduckgo_once(query, lang, deadline).await {
            Ok(hits) => Ok(hits),
            Err(Error::OutOfTime) => Err(Error::OutOfTime),
            Err(first) => match self.duckduckgo_once(query, lang, deadline).await {
                Err(Error::OutOfTime) => Err(first),
                second => second,
            },
        }
    }

    /// One request to `DuckDuckGo`, sent at its slot of the pace.
    async fn duckduckgo_once(
        &self,
        query: &str,
        lang: Lang,
        deadline: Instant,
    ) -> Result<Vec<SearchHit>, Error> {
        let slot = self.pace.take_before(deadline).ok_or(Error::OutOfTime)?;
        tokio::time::sleep_until(slot).await;
        let timeout = self.request_timeout(deadline)?;
        duckduckgo::search(
            &self.client,
            &self.config.search_endpoint,
            query,
            lang,
            timeout,
            self.config.max_page_bytes,
        )
        .await
    }

    /// One request to the fallback.
    async fn wikipedia(
        &self,
        query: &str,
        lang: Lang,
        deadline: Instant,
    ) -> Result<Vec<SearchHit>, Error> {
        let timeout = self.request_timeout(deadline)?;
        wikipedia::search(
            &self.client,
            self.config.fallback_endpoint(lang),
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

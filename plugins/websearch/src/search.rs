//! `websearch.search`: one request to `DuckDuckGo`, at its slot of the pace,
//! within the search's time.

use std::time::Duration;

use jarvis_protocol::Lang;
use tokio::time::Instant;

use crate::config::MAX_QUERY_CHARS;
use crate::{Error, SearchHit, WebSearch, duckduckgo};

impl WebSearch {
    /// Searches `query` in `lang` on `DuckDuckGo`'s HTML endpoint, once,
    /// the wait for its turn included in the configured budget.
    ///
    /// # Errors
    ///
    /// [`Error::EmptyQuery`] or [`Error::QueryTooLong`] before any request;
    /// [`Error::Unavailable`] when the engine gives no answer, with why.
    pub async fn search(&self, query: &str, lang: Lang) -> Result<Vec<SearchHit>, Error> {
        let query = query.trim();
        if query.is_empty() {
            return Err(Error::EmptyQuery);
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(Error::QueryTooLong);
        }
        self.duckduckgo(query, lang)
            .await
            .map_err(|error| Error::Unavailable(error.search_failure()))
    }

    /// One request to `DuckDuckGo`, sent at its slot of the pace.
    async fn duckduckgo(&self, query: &str, lang: Lang) -> Result<Vec<SearchHit>, Error> {
        let deadline = Instant::now() + self.config.search_budget;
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

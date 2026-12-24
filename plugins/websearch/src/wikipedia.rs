//! The fallback engine: the full-text search of a Wikipedia, through the
//! `MediaWiki` Action API (`action=query&list=search`).

use std::time::Duration;

use dom_smoothie::dom_query::Document;
use reqwest::header::{ACCEPT, USER_AGENT};
use serde::Deserialize;
use url::Url;

use crate::body::{one_line, read_limited};
use crate::config::{FALLBACK_USER_AGENT, MAX_RESULTS};
use crate::{Error, SearchHit};

/// The answer of `list=search` in `formatversion=2`. A remote API's answer
/// is read for the fields used here and the rest is ignored, as the HTML
/// endpoint's page is: the API adds fields (`searchinfo`, `continue`)
/// without a new version.
#[derive(Debug, Deserialize)]
struct Answer {
    /// Missing when the API answers with an `error` object.
    query: Option<Query>,
}

#[derive(Debug, Deserialize)]
struct Query {
    search: Vec<Found>,
}

#[derive(Debug, Deserialize)]
struct Found {
    title: String,
    /// The matching words in HTML (`<span class="searchmatch">`).
    #[serde(default)]
    snippet: String,
}

/// Searches `query` with the API at `endpoint` and gives its first results,
/// each with its article's address on the same wiki.
///
/// # Errors
///
/// [`Error::Status`] for a non-success status; [`Error::Request`] when the
/// request fails or takes past `timeout`; [`Error::BadAnswer`] when the
/// answer is not the documented JSON or reports an error.
pub(crate) async fn search(
    client: &reqwest::Client,
    endpoint: &Url,
    query: &str,
    timeout: Duration,
    max_bytes: usize,
) -> Result<Vec<SearchHit>, Error> {
    let limit = MAX_RESULTS.to_string();
    let response = client
        // reqwest takes the address by value; the engine keeps its endpoint.
        .get(endpoint.clone())
        .timeout(timeout)
        .header(USER_AGENT, FALLBACK_USER_AGENT)
        .header(ACCEPT, "application/json")
        .query(&[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", query),
            ("srlimit", limit.as_str()),
            ("srprop", "snippet"),
            ("format", "json"),
            ("formatversion", "2"),
        ])
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Status(status.as_u16()));
    }
    let (body, cut) = read_limited(response, max_bytes).await?;
    if cut {
        return Err(Error::BadAnswer(
            "the answer is past the size limit".to_owned(),
        ));
    }
    let answer: Answer =
        serde_json::from_slice(&body).map_err(|error| Error::BadAnswer(error.to_string()))?;
    let query = answer
        .query
        .ok_or_else(|| Error::BadAnswer("the answer holds no results".to_owned()))?;
    Ok(query
        .search
        .into_iter()
        .filter_map(|found| hit(endpoint, &found))
        .take(MAX_RESULTS)
        .collect())
}

/// One result: its title, its article's address and its snippet as text.
fn hit(endpoint: &Url, found: &Found) -> Option<SearchHit> {
    let title = one_line(&found.title);
    if title.is_empty() {
        return None;
    }
    Some(SearchHit {
        url: article_url(endpoint, &title)?,
        snippet: one_line(&Document::from(found.snippet.as_str()).text()),
        title,
    })
}

/// The address of the article `title` on the wiki whose API is `endpoint`:
/// `/wiki/` and the title, its spaces written `_`, as the wiki links it.
fn article_url(endpoint: &Url, title: &str) -> Option<String> {
    // A copy: the article's address is built from the endpoint, which the engine keeps.
    let mut url = endpoint.clone();
    url.set_query(None);
    url.set_path("/wiki/");
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(&title.replace(' ', "_"));
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::article_url;

    #[test]
    fn an_article_address_is_on_the_api_s_wiki_with_its_title_encoded() {
        let endpoint = Url::parse("https://fr.wikipedia.org/w/api.php").expect("a valid address");
        assert_eq!(
            article_url(&endpoint, "Clavier d'ordinateur / ergonomie").as_deref(),
            Some("https://fr.wikipedia.org/wiki/Clavier_d'ordinateur_%2F_ergonomie")
        );
    }
}

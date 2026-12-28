//! `websearch.query_api`: ask a public JSON API, and give the model its
//! answer whole when it is short, else the fields it asks for.

mod rows;

use jiff::ZonedDateTime;
use serde_json::Value;

use crate::body::read_limited;
use crate::page::{site_of, truncate};
use crate::{Error, WebSearch};

/// The most of an answer the model reads (proposed): about 1,300 tokens at
/// one per three bytes, above the longest answer of the addresses
/// `websearch.query_api` lists, the holidays of a year (1,905 bytes) or a
/// series with its next episode (1,762).
pub const MAX_ANSWER_BYTES: usize = 4_000;

/// What a public API answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiAnswer {
    /// The address it finally came from, redirects followed.
    pub url: String,
    /// Its host, named as the source.
    pub site: String,
    /// The fields asked for, one by line, or the whole answer as compact
    /// JSON when none was asked or one is missing.
    pub text: String,
    /// The fields asked for that the answer does not have, in their order.
    pub missing: Vec<String>,
    /// Whether `text` was cut at [`MAX_ANSWER_BYTES`].
    pub truncated: bool,
}

impl WebSearch {
    /// Asks `address` and keeps `fields`, each a JSON Pointer (RFC 6901)
    /// into the answer as the model reads it (parallel lists as rows, dates
    /// with their weekday); the whole answer when there is none or when one
    /// is missing: the model then reads the right name instead of guessing
    /// again.
    ///
    /// # Errors
    ///
    /// [`Error::NotJson`] for an answer that is not JSON,
    /// [`Error::AnswerTooLong`] for one past the page limit, and the errors
    /// of [`WebSearch::read`] about the address, the status and the request.
    pub async fn query_api(&self, address: &str, fields: &[String]) -> Result<ApiAnswer, Error> {
        let response = self.get(address).await?;
        let url = response.url().clone();
        let (body, cut) = read_limited(response, self.config.max_page_bytes).await?;
        if cut {
            return Err(Error::AnswerTooLong);
        }
        let answer: Value = serde_json::from_slice(&body).map_err(Error::NotJson)?;
        let answer = rows::readable(answer, ZonedDateTime::now().date());
        let (kept, missing) = kept(&answer, fields);
        let (text, truncated) = truncate(kept, MAX_ANSWER_BYTES);
        Ok(ApiAnswer {
            site: site_of(&url),
            url: url.into(),
            text,
            missing,
            truncated,
        })
    }
}

/// `fields` of `answer`, one by line, and those it does not have; `answer`
/// whole when there is none, or when one is missing.
fn kept(answer: &Value, fields: &[String]) -> (String, Vec<String>) {
    let mut lines = Vec::new();
    let mut missing = Vec::new();
    for field in fields {
        match answer.pointer(field) {
            Some(value) => lines.push(format!("{field} = {value}")),
            None => missing.push(field.clone()),
        }
    }
    let text = if lines.is_empty() || !missing.is_empty() {
        answer.to_string()
    } else {
        lines.join("\n")
    };
    (text, missing)
}

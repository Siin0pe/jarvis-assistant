//! The HTTP client, its bounded body and the decoding of a page.

use std::sync::Arc;

use mime::Mime;
use reqwest::header::CONTENT_TYPE;

use crate::config::MAX_REDIRECTS;
use crate::guard::{self, PublicOnly};
use crate::search::Pace;
use crate::{Config, Error};

/// The web search engine: one HTTP client, the limits it reads with and
/// the pace its searches share.
#[derive(Debug, Clone)]
pub struct WebSearch {
    pub(crate) client: reqwest::Client,
    pub(crate) config: Config,
    pub(crate) pace: Arc<Pace>,
}

impl WebSearch {
    /// Builds the client `config` describes.
    ///
    /// # Errors
    ///
    /// [`Error::Request`] if the client cannot be built (its TLS backend
    /// fails to start).
    pub fn new(config: Config) -> Result<Self, Error> {
        let builder = reqwest::Client::builder()
            .user_agent(config.user_agent.clone())
            .timeout(config.timeout);
        let builder = if config.allow_private_addresses {
            builder.redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        } else {
            builder
                .redirect(guard::redirects())
                .dns_resolver(PublicOnly)
        };
        let client = builder.build()?;
        let pace = Arc::new(Pace::new(config.search_interval));
        Ok(Self {
            client,
            config,
            pace,
        })
    }
}

/// Reads at most `max` bytes of a response's body, and says whether it cut
/// it. Reading chunk by chunk bounds a body no `Content-Length` describes.
pub(crate) async fn read_limited(
    mut response: reqwest::Response,
    max: usize,
) -> Result<(Vec<u8>, bool), Error> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        let room = max.saturating_sub(body.len());
        if chunk.len() > room {
            body.extend_from_slice(&chunk[..room]);
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

/// Decodes a body as its `Content-Type` charset says, else by its BOM, else
/// as UTF-8 (what `reqwest::Response::text` does, on a bounded body).
pub(crate) fn decode(body: &[u8], content_type: Option<&Mime>) -> String {
    let declared = content_type
        .and_then(|kind| kind.get_param(mime::CHARSET))
        .and_then(|label| encoding_rs::Encoding::for_label(label.as_str().as_bytes()));
    let encoding = declared
        .or_else(|| encoding_rs::Encoding::for_bom(body).map(|(encoding, _length)| encoding))
        .unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = encoding.decode(body);
    text.into_owned()
}

/// The media type `response` declares, read once with `mime` (RFC 9110's
/// grammar: quoted values, case-insensitive names) rather than by hand. A
/// header it cannot read counts as no header: both get the HTML parser.
pub(crate) fn content_type(response: &reqwest::Response) -> Option<Mime> {
    parse_content_type(response.headers().get(CONTENT_TYPE)?.to_str().ok()?)
}

/// `value`, a `Content-Type` header, as a media type; `None` when unreadable.
pub(crate) fn parse_content_type(value: &str) -> Option<Mime> {
    value.parse().ok()
}

/// `text` on one line: runs of whitespace become one space, built in one
/// string with no list of words in between.
pub(crate) fn one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{decode, one_line, parse_content_type};

    #[test]
    fn a_charset_is_read_by_the_header_grammar_not_by_semicolons() {
        // A `;` inside a quoted value ends no parameter (RFC 9110 §5.6.6), so
        // the charset is the last parameter's and the Latin-1 page decodes.
        let kind = parse_content_type(r#"text/html; note="a;charset=x"; CHARSET="ISO-8859-1""#);
        assert_eq!(decode(b"caf\xe9", kind.as_ref()), "café");
    }

    #[test]
    fn an_unreadable_header_falls_back_on_the_bom_then_utf8() {
        assert_eq!(parse_content_type("not a media type"), None);
        assert_eq!(decode("café".as_bytes(), None), "café");
    }

    #[test]
    fn one_line_joins_every_run_of_whitespace_with_one_space() {
        assert_eq!(one_line("  Météo\n\t à   Lyon  "), "Météo à Lyon");
        assert_eq!(one_line(" \n "), "");
    }
}

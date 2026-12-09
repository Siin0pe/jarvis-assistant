//! The HTTP client, its bounded body and the decoding of a page (JAR-24).

use reqwest::header::CONTENT_TYPE;

use crate::config::MAX_REDIRECTS;
use crate::guard::{self, PublicOnly};
use crate::{Config, Error};

/// The web search engine: one HTTP client and the limits it reads with.
#[derive(Debug, Clone)]
pub struct WebSearch {
    pub(crate) client: reqwest::Client,
    pub(crate) config: Config,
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
        Ok(Self { client, config })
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
pub(crate) fn decode(body: &[u8], content_type: Option<&str>) -> String {
    let declared = content_type
        .and_then(charset)
        .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()));
    let encoding = declared
        .or_else(|| encoding_rs::Encoding::for_bom(body).map(|(encoding, _length)| encoding))
        .unwrap_or(encoding_rs::UTF_8);
    let (text, _, _) = encoding.decode(body);
    text.into_owned()
}

/// The `Content-Type` header of `response`, lowercased later by its reader.
pub(crate) fn content_type(response: &reqwest::Response) -> Option<String> {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// The `charset` parameter of a `Content-Type` value, quotes removed.
fn charset(content_type: &str) -> Option<&str> {
    content_type
        .split(';')
        .skip(1)
        .filter_map(|parameter| parameter.trim().split_once('='))
        .find(|(name, _value)| name.trim().eq_ignore_ascii_case("charset"))
        .map(|(_name, value)| value.trim().trim_matches('"'))
        .filter(|value| !value.is_empty())
}

/// `text` on one line: runs of whitespace become one space.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

//! `websearch.read`: fetch a page, clean it to its article text and name the
//! address it came from (JAR-24).

use dom_smoothie::{Config as ReadabilityConfig, Readability, TextMode};
use url::Url;

use crate::WebSearch;
use crate::client::{content_type, decode, one_line, read_limited};
use crate::guard::{is_private, refusal};

/// A page `websearch.read` read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The address it finally came from, redirects followed.
    pub url: String,
    /// Its title, the site's name when the page gives none.
    pub title: String,
    /// Its site, as the page names it, else its host.
    pub site: String,
    /// Its article text, cut to the configured limit.
    pub text: String,
    /// Whether the page or its text was cut at a limit.
    pub truncated: bool,
}

impl WebSearch {
    /// Reads `address` and gives its article text.
    ///
    /// # Errors
    ///
    /// [`crate::Error::BadUrl`] if `address` is not a URL,
    /// [`crate::Error::UnsupportedScheme`] if it is not `http(s)`,
    /// [`crate::Error::PrivateAddress`] if it is on this machine or a private
    /// network, [`crate::Error::Status`] for a non-success status,
    /// [`crate::Error::UnsupportedContent`] for anything but an HTML or plain
    /// text page, [`crate::Error::NoText`] when there is nothing to read, and
    /// [`crate::Error::Request`] when the request fails or takes past the
    /// configured timeout.
    pub async fn read(&self, address: &str) -> Result<Page, crate::Error> {
        let url = Url::parse(address).map_err(crate::Error::BadUrl)?;
        self.check_address(&url)?;
        let response = self.client.get(url).send().await.map_err(refusal)?;
        let status = response.status();
        if !status.is_success() {
            return Err(crate::Error::Status(status.as_u16()));
        }
        let final_url = response.url().clone();
        let kind = content_type(&response);
        let essence = essence(kind.as_deref());
        if !is_readable(&essence) {
            return Err(crate::Error::UnsupportedContent(essence));
        }
        let (body, cut) = read_limited(response, self.config.max_page_bytes).await?;
        let decoded = decode(&body, kind.as_deref());
        if essence == "text/plain" {
            let page = plain(&decoded, &final_url, cut, self.config.max_text_bytes);
            if page.text.is_empty() {
                return Err(crate::Error::NoText);
            }
            return Ok(page);
        }
        self.clean(&decoded, &final_url, cut)
    }

    /// Refuses what this tool does not read: another scheme, or an address
    /// on this machine or a private network.
    fn check_address(&self, url: &Url) -> Result<(), crate::Error> {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(crate::Error::UnsupportedScheme);
        }
        if !self.config.allow_private_addresses && is_private(url) {
            return Err(crate::Error::PrivateAddress);
        }
        Ok(())
    }

    /// The article text of an HTML page.
    fn clean(&self, html: &str, url: &Url, cut: bool) -> Result<Page, crate::Error> {
        let config = ReadabilityConfig {
            text_mode: TextMode::Formatted,
            ..ReadabilityConfig::default()
        };
        let mut readability = Readability::new(html, Some(url.as_str()), Some(config))
            .map_err(|error| crate::Error::Clean(error.to_string()))?;
        let article = readability.parse().map_err(|error| match error {
            dom_smoothie::ReadabilityError::GrabFailed => crate::Error::NoText,
            other => crate::Error::Clean(other.to_string()),
        })?;
        let text = normalize_text(&article.text_content);
        if text.is_empty() {
            return Err(crate::Error::NoText);
        }
        let (text, text_cut) = truncate(&text, self.config.max_text_bytes);
        let site = article
            .site_name
            .map(|name| one_line(&name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| site_of(url));
        let title = one_line(&article.title);
        let title = if title.is_empty() {
            site.clone()
        } else {
            title
        };
        Ok(Page {
            url: url.to_string(),
            title,
            site,
            text,
            truncated: cut || text_cut,
        })
    }
}

/// A plain-text page: its text as it is, no readability pass.
fn plain(body: &str, url: &Url, cut: bool, max_text: usize) -> Page {
    let text = normalize_text(body);
    let (text, text_cut) = truncate(&text, max_text);
    let site = site_of(url);
    Page {
        url: url.to_string(),
        title: site.clone(),
        site,
        text,
        truncated: cut || text_cut,
    }
}

/// The media type of a `Content-Type` value, lowercased and without its
/// parameters; empty when the server gave none.
fn essence(content_type: Option<&str>) -> String {
    content_type
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Whether this tool reads that media type. A server that names none gets
/// the HTML parser, which is what most such servers mean.
fn is_readable(essence: &str) -> bool {
    matches!(
        essence,
        "" | "text/html" | "application/xhtml+xml" | "text/plain"
    )
}

/// The host of `url` without a leading `www.`.
fn site_of(url: &Url) -> String {
    url.host_str()
        .map(|host| host.strip_prefix("www.").unwrap_or(host).to_owned())
        .unwrap_or_default()
}

/// `text` with its lines trimmed and at most one blank line between
/// paragraphs.
fn normalize_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = Vec::new();
    let mut blank = false;
    for line in normalized.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            if !lines.is_empty() && !blank {
                lines.push("");
                blank = true;
            }
        } else {
            lines.push(line);
            blank = false;
        }
    }
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

/// `text` cut to `max_bytes`, on a character boundary, and whether it was.
fn truncate(text: &str, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text.to_owned(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].trim_end().to_owned(), true)
}

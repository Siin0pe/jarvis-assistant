//! The HTTP client and the pace its searches share.

use std::sync::Arc;

use crate::config::MAX_REDIRECTS;
use crate::guard::{self, PublicOnly};
use crate::pace::Pace;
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

//! The only module that goes online: Open-Meteo's geocoding and forecast,
//! over HTTPS, following no redirect. No address is ever written anywhere:
//! it holds the user's city or its coordinates.

use std::time::Duration;

use jarvis_protocol::Sky;

use crate::forecast::{self, PLACES_MAX, Place};

/// The city's name goes here.
const GEOCODING: &str = "https://geocoding-api.open-meteo.com/v1/search";

/// The coordinates go here.
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";

/// A request's limit, body included: the tool timeout (§6.2).
const TIMEOUT: Duration = Duration::from_secs(30);

/// The most of an answer read, far above the few fields of one place or of
/// one current weather.
const BODY_BYTES: usize = 64 * 1024;

/// Named to the service, with where to find its author.
const USER_AGENT: &str = concat!(
    "Jarvis/",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

/// Where the plugin reads, which its tests move to this machine.
#[derive(Debug, Clone)]
pub struct Config {
    /// The geocoding's address.
    pub geocoding: String,
    /// The forecast's address.
    pub forecast: String,
    /// Refuses any address that is not `https`.
    pub https_only: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            geocoding: GEOCODING.to_owned(),
            forecast: FORECAST.to_owned(),
            https_only: true,
        }
    }
}

/// Why a read came to nothing.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The request failed: no network, a timeout, a client not built.
    #[error("the request failed")]
    Request(#[from] reqwest::Error),
    /// The answer is not what Open-Meteo sends.
    #[error("unreadable answer")]
    Answer(#[from] serde_json::Error),
    /// Another status than success, a redirect included.
    #[error("answered with status {0}")]
    Status(u16),
    /// An answer past `BODY_BYTES`.
    #[error("answer too large")]
    TooLarge,
}

/// Open-Meteo, as the plugin asks it.
#[derive(Debug)]
pub(crate) struct OpenMeteo {
    client: reqwest::Client,
    config: Config,
}

impl OpenMeteo {
    pub(crate) fn new(config: Config) -> Result<Self, ReadError> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .https_only(config.https_only)
            // Two hosts, and nowhere they would send the city on.
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self { client, config })
    }

    /// The places named `city`, with their region and country.
    pub(crate) async fn places(&self, city: &str) -> Result<Vec<Place>, ReadError> {
        let count = PLACES_MAX.to_string();
        let query = [
            ("name", city),
            ("count", count.as_str()),
            ("language", "fr"),
        ];
        let request = self.client.get(&self.config.geocoding).query(&query);
        Ok(forecast::places(&body(request).await?)?)
    }

    /// The weather at `place` now.
    pub(crate) async fn current(&self, place: &Place) -> Result<Option<(i16, Sky)>, ReadError> {
        let (latitude, longitude) = (place.latitude.to_string(), place.longitude.to_string());
        let query = [
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "temperature_2m,weather_code"),
        ];
        let request = self.client.get(&self.config.forecast).query(&query);
        Ok(forecast::current(&body(request).await?)?)
    }
}

/// The body of `request`'s successful answer, bounded.
async fn body(request: reqwest::RequestBuilder) -> Result<Vec<u8>, ReadError> {
    let mut response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(ReadError::Status(status.as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > BODY_BYTES {
            return Err(ReadError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

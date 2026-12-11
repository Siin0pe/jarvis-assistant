//! The profile's base URL: the one address llama-server may listen on.

use url::Url;

use super::error::ProfileError;

/// The only host llama-server may listen on (ADR-0002).
pub(super) const HOST: &str = "127.0.0.1";

/// The port of `http://127.0.0.1:<port>`; anything else is refused.
pub(super) fn local_port(base_url: &str) -> Result<u16, ProfileError> {
    let bad = || ProfileError::BadBaseUrl(base_url.to_owned());
    let url = Url::parse(base_url).map_err(|_unparsable| bad())?;
    let plain = url.scheme() == "http"
        && url.host_str() == Some(HOST)
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    match url.port() {
        Some(port) if plain && port != 0 => Ok(port),
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests;

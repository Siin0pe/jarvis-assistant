//! The browser that shows a sign-in page: the system's default one, or a
//! test's.

use std::sync::Arc;

use jarvis_protocol::{ConnectError, ConnectionFailure};
use open::that_detached;

/// Opens an address in a browser.
pub trait Browser: Send + Sync {
    /// Opens `url`, without waiting for the page.
    ///
    /// # Errors
    ///
    /// Why it could not be opened, for the log.
    fn open(&self, url: &str) -> Result<(), String>;
}

/// The system's default browser, through its handler for addresses.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemBrowser;

impl Browser for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        that_detached(url).map_err(|err| err.to_string())
    }
}

/// Opens `url` with `browser` off the async threads: it starts a process.
pub(super) async fn open(browser: &Arc<dyn Browser>, url: &str) -> Result<(), ConnectError> {
    let browser = Arc::clone(browser);
    // A copy: one caller lends a URL its sign-in session keeps.
    let url = url.to_owned();
    let opened = tokio::task::spawn_blocking(move || browser.open(&url)).await;
    let detail = match opened {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(reason)) => reason,
        Err(err) => format!("the browser's thread ended: {err}"),
    };
    Err(ConnectError::Failed {
        failure: ConnectionFailure::BrowserUnavailable,
        detail,
    })
}

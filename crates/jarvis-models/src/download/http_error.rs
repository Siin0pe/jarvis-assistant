//! The HTTP client's error of a download, in a module of its own so that
//! `error` can hold it without importing `download`, which imports `error`
//! (docs/rules/code.md, « Split by dependency too »: no module cycle).

/// The HTTP client's error of a download, kept apart from
/// [`ModelsError`](crate::ModelsError) so that the crate's error type names
/// no client type: `download` owns the client, and this type owns its error
/// (docs/rules/code.md, « Edges hold the outside »; JAR-272).
///
/// Its `Display` and its source are the client's error unchanged.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct HttpError(#[from] reqwest::Error);

impl HttpError {
    /// Whether the request was refused because the server redirected it.
    #[must_use]
    pub fn is_redirect(&self) -> bool {
        self.0.is_redirect()
    }

    /// Whether the request failed because it timed out.
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        self.0.is_timeout()
    }
}

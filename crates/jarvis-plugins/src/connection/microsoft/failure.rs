//! Why a Microsoft account could not be reached or signed in to.

use jarvis_protocol::{ConnectError, ConnectionFailure};

/// Why. No variant holds a token or what Microsoft answered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum MicrosoftError {
    /// No refresh token is kept, or Microsoft refuses it.
    #[error("Microsoft asks for a sign-in")]
    SignIn,
    /// The credential store failed.
    #[error("the credential store failed: {0}")]
    Vault(String),
    /// Microsoft could not be reached.
    #[error("Microsoft could not be reached: {0}")]
    Unreachable(String),
    /// Microsoft refused the request for another reason.
    #[error("Microsoft refused: {0}")]
    Refused(String),
}

impl From<MicrosoftError> for ConnectError {
    fn from(err: MicrosoftError) -> Self {
        let failure = match err {
            MicrosoftError::SignIn => return Self::AuthorizationRequired,
            MicrosoftError::Vault(_) => ConnectionFailure::VaultUnavailable,
            MicrosoftError::Unreachable(_) => ConnectionFailure::Unreachable,
            MicrosoftError::Refused(_) => ConnectionFailure::AuthorizationRefused,
        };
        Self::Failed {
            failure,
            detail: err.to_string(),
        }
    }
}

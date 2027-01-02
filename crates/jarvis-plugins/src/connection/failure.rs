//! What a failure with a connection's server is, for the user (a
//! [`ConnectionFailure`]) and for the log, told without the server's own
//! words: an rmcp or OAuth error's `Display` may quote what the server sent.

use std::error::Error;

use jarvis_protocol::{ConnectError, ConnectionFailure};
use rmcp::service::{ClientInitializeError, ServiceError};
use rmcp::transport::auth::AuthError;
use rmcp::transport::streamable_http_client::{
    AuthRequiredError, HttpStatusError, InsufficientScopeError,
};

use crate::describe;

fn failed(failure: ConnectionFailure, detail: &str) -> ConnectError {
    ConnectError::Failed {
        failure,
        // A copy: most callers pass a literal, and `auth` lends its reason.
        detail: detail.to_owned(),
    }
}

/// An error of the authorization: discovery, registration, code exchange,
/// refresh, or the vault.
pub(super) fn auth(err: &AuthError) -> ConnectError {
    use ConnectionFailure::{
        AuthorizationRefused, AuthorizationUnsupported, Unreachable, VaultUnavailable,
    };
    match err {
        AuthError::AuthorizationRequired
        | AuthError::TokenRefreshRejected(_)
        | AuthError::TokenExpired => ConnectError::AuthorizationRequired,
        // Jarvis's own message, which names no token.
        AuthError::CredentialStoreError(reason) => failed(VaultUnavailable, reason),
        AuthError::HttpError(_) | AuthError::DiscoveryRequestFailed { .. } => {
            failed(Unreachable, "the authorization server could not be reached")
        }
        AuthError::TokenRefreshFailed(_) => failed(Unreachable, "the token could not be refreshed"),
        AuthError::NoAuthorizationSupport
        | AuthError::PkceUnsupported
        | AuthError::MetadataError(_)
        | AuthError::ProtectedResourceMetadataInvalid { .. }
        | AuthError::AuthorizationServersUnavailable { .. } => failed(
            AuthorizationUnsupported,
            "the server's authorization metadata is missing or unusable",
        ),
        AuthError::RegistrationFailed(_) => failed(
            AuthorizationUnsupported,
            "the authorization server registers no client Jarvis can be",
        ),
        AuthError::AuthorizationServerMismatch { .. }
        | AuthError::AuthorizationServerMissingIssuer { .. } => failed(
            AuthorizationRefused,
            "the answer came from another authorization server",
        ),
        AuthError::TokenExchangeFailed(_) => failed(AuthorizationRefused, "the code was refused"),
        _ => failed(AuthorizationRefused, "the sign-in failed"),
    }
}

/// What a transport error says: a sign-in to ask for, or a server that
/// cannot be reached.
fn transport(err: &(dyn Error + 'static)) -> ConnectError {
    let mut next = Some(err);
    while let Some(cause) = next {
        next = cause.source();
        if cause.is::<AuthRequiredError>() || cause.is::<InsufficientScopeError>() {
            return ConnectError::AuthorizationRequired;
        }
        if let Some(auth_error) = cause.downcast_ref::<AuthError>() {
            return auth(auth_error);
        }
        if cause.is::<HttpStatusError>() {
            return failed(
                ConnectionFailure::Unreachable,
                "the server answered an error status",
            );
        }
    }
    failed(
        ConnectionFailure::Unreachable,
        "the server could not be reached",
    )
}

/// An MCP initialisation that failed.
pub(super) fn initialization(err: &ClientInitializeError) -> ConnectError {
    match err {
        ClientInitializeError::TransportError { error, .. } => transport(error),
        ClientInitializeError::ConnectionClosed(_) => failed(
            ConnectionFailure::Unreachable,
            "the connection closed during initialization",
        ),
        other => failed(ConnectionFailure::NotMcp, &describe::initialization(other)),
    }
}

/// A request that failed after the initialisation: the tool list.
pub(super) fn request(err: &ServiceError) -> ConnectError {
    let detail = describe::request(err);
    match err {
        ServiceError::Timeout { .. } => failed(ConnectionFailure::TimedOut, &detail),
        ServiceError::McpError(_) | ServiceError::UnexpectedResponse => {
            failed(ConnectionFailure::NotMcp, &detail)
        }
        ServiceError::TransportSend(error) => transport(error),
        _ => failed(ConnectionFailure::Unreachable, &detail),
    }
}

#[cfg(test)]
mod tests {
    use super::{AuthError, AuthRequiredError, ConnectError, ConnectionFailure, auth, transport};

    #[test]
    fn a_refused_or_missing_token_asks_for_a_sign_in() {
        for err in [
            AuthError::AuthorizationRequired,
            AuthError::TokenExpired,
            AuthError::TokenRefreshRejected("invalid_grant".to_owned()),
        ] {
            assert_eq!(auth(&err), ConnectError::AuthorizationRequired, "{err}");
        }
    }

    #[test]
    fn the_detail_never_quotes_the_server() {
        let secret = "le serveur dit: votre jeton ya29.SECRET";
        let err = auth(&AuthError::TokenExchangeFailed(secret.to_owned()));
        let ConnectError::Failed { failure, detail } = err else {
            panic!("a failure");
        };
        assert_eq!(failure, ConnectionFailure::AuthorizationRefused);
        assert!(!detail.contains("SECRET"), "{detail}");
    }

    #[test]
    fn a_vault_that_fails_is_told_as_such() {
        let err = auth(&AuthError::CredentialStoreError(
            "the credential store is locked".to_owned(),
        ));
        assert!(matches!(
            err,
            ConnectError::Failed {
                failure: ConnectionFailure::VaultUnavailable,
                ..
            }
        ));
    }

    #[test]
    fn a_challenge_in_the_transport_asks_for_a_sign_in() {
        let challenge = AuthRequiredError::new("Bearer resource_metadata=\"x\"".to_owned());
        assert_eq!(transport(&challenge), ConnectError::AuthorizationRequired);
    }
}

//! What a failure with a plugin's server is, told without the server's own
//! words: an rmcp error's `Display` quotes the peer's message, which may hold
//! user content, and these descriptions go to the logs and to a plugin's
//! `failed` state (ADR-0013: untrusted output is never logged).

use rmcp::service::{ClientInitializeError, ServiceError};

/// A request that failed (`tools/call`, `tools/list`).
pub(crate) fn request(err: &ServiceError) -> String {
    match err {
        ServiceError::McpError(error) => format!("the server answered error {}", error.code.0),
        ServiceError::TransportSend(_) => "the request could not be sent".to_owned(),
        ServiceError::TransportClosed => "the connection closed".to_owned(),
        ServiceError::UnexpectedResponse => "the server sent an unexpected answer".to_owned(),
        ServiceError::Cancelled { .. } => "the request was cancelled".to_owned(),
        ServiceError::Timeout { .. } => "the server did not answer in time".to_owned(),
        _ => "the request failed".to_owned(),
    }
}

/// What the model reads of a failed call: the server's words, after
/// whether it refused the call (its arguments, say) or did not answer.
pub(crate) fn for_the_model(err: &ServiceError) -> String {
    match err {
        ServiceError::McpError(_) => format!("the plugin refused the call: {err}"),
        _ => format!("the plugin did not answer: {err}"),
    }
}

/// An MCP initialization that failed.
pub(crate) fn initialization(err: &ClientInitializeError) -> String {
    match err {
        ClientInitializeError::JsonRpcError(error) => {
            format!("the server answered error {}", error.code.0)
        }
        ClientInitializeError::ConnectionClosed(_) => {
            "the connection closed during initialization".to_owned()
        }
        ClientInitializeError::NoCompatibleProtocolVersion { .. } => {
            "no MCP version in common".to_owned()
        }
        _ => "the initialization failed".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use rmcp::model::ErrorData;

    use super::{ClientInitializeError, ServiceError, for_the_model, initialization, request};

    #[test]
    fn names_the_code_never_the_message() {
        let secret = "cannot send to bob@x.com: 'Re: contrat confidentiel'";
        let call = request(&ServiceError::McpError(ErrorData::internal_error(
            secret, None,
        )));
        assert_eq!(call, "the server answered error -32603");
        let init = initialization(&ClientInitializeError::JsonRpcError(
            ErrorData::invalid_request(secret, None),
        ));
        assert_eq!(init, "the server answered error -32600");
        let closed = initialization(&ClientInitializeError::ConnectionClosed(secret.to_owned()));
        assert!(!closed.contains("bob"), "{closed}");
    }

    #[test]
    fn tells_the_model_a_refusal_from_a_silence() {
        let refused = for_the_model(&ServiceError::McpError(ErrorData::invalid_params(
            "text is missing",
            None,
        )));
        assert!(
            refused.starts_with("the plugin refused the call"),
            "{refused}"
        );
        assert!(refused.contains("text is missing"), "{refused}");
        let silent = for_the_model(&ServiceError::TransportClosed);
        assert!(silent.starts_with("the plugin did not answer"), "{silent}");
    }
}

//! The Secret Service, reached over the D-Bus session bus (ADR-0014).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use dbus_secret_service_keyring_store::Store;
use keyring_core::CredentialStore;

/// How long the store waits for the session bus to accept it before giving
/// up: 5 s, a project default (the spec gives no value).
pub(super) const SECRET_SERVICE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// The system credential store. A bus that accepts the connection but never
/// answers makes it fail after [`SECRET_SERVICE_CONNECT_TIMEOUT`] instead of
/// blocking.
pub(super) fn store() -> keyring_core::Result<Arc<CredentialStore>> {
    let seconds = SECRET_SERVICE_CONNECT_TIMEOUT.as_secs().to_string();
    let config = HashMap::from([("connect-timeout", seconds.as_str())]);
    let store = Store::new_with_configuration(&config)?;
    Ok(store)
}

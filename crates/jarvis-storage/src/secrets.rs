//! Secrets in the system credential store (spec §6.6): API keys and tokens
//! never go to disk or to the logs. The store is the Windows Credential
//! Manager, the Linux Secret Service or the macOS Keychain (ADR-0014).

pub(crate) mod error;
pub use self::error::SecretError;

use std::fmt;
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry};

#[cfg(target_os = "macos")]
use apple_native_keyring_store::keychain::Store;
#[cfg(target_os = "linux")]
use dbus_secret_service_keyring_store::Store;
#[cfg(windows)]
use windows_native_keyring_store::Store;

use crate::error::{Result, StorageError};

/// `?` on the credential store's calls: the outside error enters the crate's
/// here, in the module that owns the store, so `error` names no outside crate
/// (docs/rules/code.md, « Edges hold the outside »).
trait Credentials<T> {
    /// The result with the crate's error.
    fn secret(self) -> Result<T>;
}

impl<T> Credentials<T> for std::result::Result<T, keyring_core::Error> {
    fn secret(self) -> Result<T> {
        self.map_err(|err| StorageError::from(SecretError::from(err)))
    }
}

/// Service name under which Jarvis stores its credentials.
pub const SERVICE: &str = "jarvis";

/// Access to Jarvis's secrets, each one named by a key such as
/// `jarvis.websearch/api_key`.
#[derive(Clone)]
pub struct Secrets {
    store: Arc<CredentialStore>,
}

impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Secrets")
            .field("store", &self.store.vendor())
            .finish()
    }
}

impl Secrets {
    /// Uses `store`, for example the `keyring_core::mock` store in tests.
    #[must_use]
    pub fn new(store: Arc<CredentialStore>) -> Self {
        Self { store }
    }

    /// Uses the credential store of the system Jarvis runs on: the Windows
    /// Credential Manager, the Linux Secret Service (gnome-keyring or the
    /// KWallet daemon) or the macOS login Keychain (ADR-0014). The caller
    /// needs no `cfg`: the store is chosen at compile time.
    ///
    /// There is no file fallback. On Linux, the store connects to the
    /// Secret Service here, so a system without a session bus or a daemon
    /// fails now rather than keeping secrets somewhere less safe; a bus
    /// that accepts the connection but never answers fails it after 5 s
    /// (JAR-63). On macOS,
    /// the Keychain is only reached by [`set`](Self::set),
    /// [`get`](Self::get) and [`delete`](Self::delete), which then fail
    /// with the same error.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`] when the store
    /// cannot be opened, for example when no Secret Service runs.
    pub fn system() -> Result<Self> {
        Ok(Self::new(system_store()?))
    }

    /// Stores `value` under `key`, replacing any previous value.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`] when the store
    /// refuses it.
    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.entry(key)?.set_password(value).secret()
    }

    /// The value stored under `key`, `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`] when the store
    /// fails for another reason than a missing entry.
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(err) => Err(err).secret(),
        }
    }

    /// Deletes the value stored under `key`; `false` when there was none.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`] when the store
    /// fails for another reason than a missing entry.
    pub fn delete(&self, key: &str) -> Result<bool> {
        match self.entry(key)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring_core::Error::NoEntry) => Ok(false),
            Err(err) => Err(err).secret(),
        }
    }

    fn entry(&self, key: &str) -> Result<Entry> {
        Entry::new_in_store(&self.store, SERVICE, key).secret()
    }
}

/// The Windows Credential Manager.
#[cfg(windows)]
fn system_store() -> Result<Arc<CredentialStore>> {
    let store = Store::new().secret()?;
    Ok(store)
}

/// How long the Linux store waits for the session bus to accept it before
/// giving up: 5 s, set in JAR-63 (the spec gives no value).
#[cfg(target_os = "linux")]
const SECRET_SERVICE_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The Secret Service, reached over the D-Bus session bus. A bus that
/// accepts the connection but never answers makes it fail after
/// [`SECRET_SERVICE_CONNECT_TIMEOUT`] instead of blocking.
#[cfg(target_os = "linux")]
fn system_store() -> Result<Arc<CredentialStore>> {
    let seconds = SECRET_SERVICE_CONNECT_TIMEOUT.as_secs().to_string();
    let config = std::collections::HashMap::from([("connect-timeout", seconds.as_str())]);
    let store = Store::new_with_configuration(&config).secret()?;
    Ok(store)
}

/// The login Keychain.
#[cfg(target_os = "macos")]
fn system_store() -> Result<Arc<CredentialStore>> {
    let store = Store::new().secret()?;
    Ok(store)
}

#[cfg(test)]
mod tests;

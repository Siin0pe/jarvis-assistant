//! Secrets in the system credential store (spec §6.6): API keys and tokens
//! never go to disk or to the logs. The store is the Windows Credential
//! Manager, the Linux Secret Service or the macOS Keychain (ADR-0014).

use std::fmt;
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry};

use crate::error::Result;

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

    /// Uses the Windows Credential Manager.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// cannot be opened.
    #[cfg(windows)]
    pub fn windows() -> Result<Self> {
        let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new()?;
        Ok(Self::new(store))
    }

    /// Uses the Secret Service, the desktop credential store of Linux
    /// (gnome-keyring or KWallet daemon). There is no file fallback: on a
    /// headless system without a daemon, this fails and the caller reports
    /// it, rather than storing secrets somewhere less safe.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// cannot be opened, for example when no Secret Service daemon runs.
    #[cfg(target_os = "linux")]
    pub fn linux() -> Result<Self> {
        let store: Arc<CredentialStore> = dbus_secret_service_keyring_store::Store::new()?;
        Ok(Self::new(store))
    }

    /// Uses the macOS login Keychain.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// cannot be opened.
    #[cfg(target_os = "macos")]
    pub fn macos() -> Result<Self> {
        let store: Arc<CredentialStore> = apple_native_keyring_store::keychain::Store::new()?;
        Ok(Self::new(store))
    }

    /// Stores `value` under `key`, replacing any previous value.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// refuses it.
    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        Ok(self.entry(key)?.set_password(value)?)
    }

    /// The value stored under `key`, `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// fails for another reason than a missing entry.
    pub fn get(&self, key: &str) -> Result<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Deletes the value stored under `key`; `false` when there was none.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// fails for another reason than a missing entry.
    pub fn delete(&self, key: &str) -> Result<bool> {
        match self.entry(key)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring_core::Error::NoEntry) => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    fn entry(&self, key: &str) -> Result<Entry> {
        Ok(Entry::new_in_store(&self.store, SERVICE, key)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secrets() -> Secrets {
        let store: Arc<CredentialStore> = keyring_core::mock::Store::new().unwrap();
        Secrets::new(store)
    }

    #[test]
    fn set_get_delete() {
        let secrets = secrets();
        assert_eq!(secrets.get("jarvis.websearch/api_key").unwrap(), None);
        secrets.set("jarvis.websearch/api_key", "s3cret").unwrap();
        assert_eq!(
            secrets.get("jarvis.websearch/api_key").unwrap().as_deref(),
            Some("s3cret")
        );
        assert!(secrets.delete("jarvis.websearch/api_key").unwrap());
        assert!(!secrets.delete("jarvis.websearch/api_key").unwrap());
        assert_eq!(secrets.get("jarvis.websearch/api_key").unwrap(), None);
    }

    #[test]
    fn debug_never_shows_values() {
        let secrets = secrets();
        secrets.set("key", "s3cret").unwrap();
        assert!(!format!("{secrets:?}").contains("s3cret"));
    }
}

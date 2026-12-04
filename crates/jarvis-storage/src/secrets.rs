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

    /// Uses the credential store of the system Jarvis runs on: the Windows
    /// Credential Manager, the Linux Secret Service (gnome-keyring or the
    /// KWallet daemon) or the macOS login Keychain (ADR-0014). The caller
    /// needs no `cfg`: the store is chosen at compile time.
    ///
    /// There is no file fallback. On Linux, the store connects to the
    /// Secret Service here, so a system without a session bus or a daemon
    /// fails now rather than keeping secrets somewhere less safe. The
    /// connection has no time limit yet: a bus that accepts it but never
    /// answers blocks this call (the limit awaits a value from the spec). On macOS,
    /// the Keychain is only reached by [`set`](Self::set),
    /// [`get`](Self::get) and [`delete`](Self::delete), which then fail
    /// with the same error.
    ///
    /// # Errors
    ///
    /// [`StorageError::Secret`](crate::StorageError::Secret) when the store
    /// cannot be opened, for example when no Secret Service runs.
    pub fn system() -> Result<Self> {
        Ok(Self::new(system_store()?))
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

/// The Windows Credential Manager.
#[cfg(windows)]
fn system_store() -> Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

/// The Secret Service, reached over the D-Bus session bus.
#[cfg(target_os = "linux")]
fn system_store() -> Result<Arc<CredentialStore>> {
    Ok(dbus_secret_service_keyring_store::Store::new()?)
}

/// The login Keychain.
#[cfg(target_os = "macos")]
fn system_store() -> Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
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

    /// The vendor name of each system's store, as its crate reports it.
    #[cfg(windows)]
    const SYSTEM_VENDOR: &str = "Windows";
    #[cfg(target_os = "linux")]
    const SYSTEM_VENDOR: &str = "Secret Service";
    #[cfg(target_os = "macos")]
    const SYSTEM_VENDOR: &str = "macOS Keychain";

    #[test]
    fn system_uses_the_store_of_this_system() {
        match Secrets::system() {
            Ok(secrets) => {
                let debug = format!("{secrets:?}");
                assert!(debug.contains(SYSTEM_VENDOR), "{debug}");
            }
            // A Linux runner without a Secret Service: the connection's
            // own error, never a fallback store.
            Err(err) => assert!(
                cfg!(target_os = "linux")
                    && matches!(
                        err,
                        crate::StorageError::Secret(keyring_core::Error::PlatformFailure(_))
                    ),
                "{err}"
            ),
        }
    }

    #[test]
    fn debug_never_shows_values() {
        let secrets = secrets();
        secrets.set("key", "s3cret").unwrap();
        assert!(!format!("{secrets:?}").contains("s3cret"));
    }
}

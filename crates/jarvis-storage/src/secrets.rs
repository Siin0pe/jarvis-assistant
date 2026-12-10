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
/// (AGENTS.md, « Edges hold the outside »).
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
        self.entry(key)?.set_password(value).secret()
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
            Err(err) => Err(err).secret(),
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
                        crate::StorageError::Secret(SecretError(
                            keyring_core::Error::PlatformFailure(_)
                        ))
                    ),
                "{err}"
            ),
        }
    }

    /// Set in the child process of
    /// [`a_session_bus_that_never_answers_times_out`].
    #[cfg(target_os = "linux")]
    const SILENT_BUS_CHILD: &str = "JARVIS_TEST_SILENT_BUS_CHILD";

    /// A session bus that accepts the connection but never answers: the
    /// store gives up after its connect timeout instead of blocking.
    ///
    /// The bus address is an environment variable, so the call runs in a
    /// child process (this test binary again): setting it here would race
    /// the other tests.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_session_bus_that_never_answers_times_out() {
        use std::os::unix::net::UnixListener;
        use std::process::Command;
        use std::time::{Duration, Instant};

        if std::env::var_os(SILENT_BUS_CHILD).is_some() {
            let started = Instant::now();
            let result = Secrets::system();
            let waited = started.elapsed();
            assert!(
                matches!(
                    result,
                    Err(crate::StorageError::Secret(SecretError(
                        keyring_core::Error::PlatformFailure(_)
                    )))
                ),
                "{result:?}"
            );
            // Not before the timeout: it waited for the bus, then gave up.
            assert!(waited >= SECRET_SERVICE_CONNECT_TIMEOUT, "{waited:?}");
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("bus");
        let listener = UnixListener::bind(&socket).unwrap();
        // Accepts every connection and keeps it open, saying nothing.
        std::thread::spawn(move || {
            let mut held = Vec::new();
            while let Ok((connection, _)) = listener.accept() {
                held.push(connection);
            }
        });

        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "secrets::tests::a_session_bus_that_never_answers_times_out",
            ])
            .env(SILENT_BUS_CHILD, "1")
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", socket.display()),
            )
            .spawn()
            .unwrap();
        // Far above the timeout: past it, the call is blocked for good.
        let deadline = Instant::now() + SECRET_SERVICE_CONNECT_TIMEOUT * 4;
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() > deadline {
                child.kill().unwrap();
                panic!("Secrets::system() blocked on a silent session bus");
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "the child test failed: {status}");
    }

    #[test]
    fn debug_never_shows_values() {
        let secrets = secrets();
        secrets.set("key", "s3cret").unwrap();
        assert!(!format!("{secrets:?}").contains("s3cret"));
    }

    /// Makes the next call on `key` fail in the mock store.
    fn refuse(secrets: &Secrets, key: &str) {
        let entry = secrets.entry(key).unwrap();
        let cred = entry
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .unwrap();
        cred.set_error(keyring_core::Error::Invalid(
            "key".to_owned(),
            "test".into(),
        ));
    }

    #[test]
    fn a_store_that_refuses_a_write_is_an_error() {
        let secrets = secrets();
        refuse(&secrets, "api_key");
        assert!(matches!(
            secrets.set("api_key", "s3cret"),
            Err(crate::StorageError::Secret(_))
        ));
    }

    #[test]
    fn a_store_that_fails_a_read_is_an_error() {
        let secrets = secrets();
        refuse(&secrets, "api_key");
        assert!(matches!(
            secrets.get("api_key"),
            Err(crate::StorageError::Secret(_))
        ));
    }

    #[test]
    fn a_store_that_refuses_a_delete_is_an_error() {
        let secrets = secrets();
        secrets.set("api_key", "s3cret").unwrap();
        refuse(&secrets, "api_key");
        assert!(matches!(
            secrets.delete("api_key"),
            Err(crate::StorageError::Secret(_))
        ));
    }
}

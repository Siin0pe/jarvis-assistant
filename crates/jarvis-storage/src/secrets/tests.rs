#[cfg(target_os = "linux")]
use super::system;
use super::{Arc, CredentialStore, SecretError, Secrets};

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
                    crate::StorageError::Secret(SecretError(keyring_core::Error::PlatformFailure(
                        _
                    )))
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
        assert!(
            waited >= system::SECRET_SERVICE_CONNECT_TIMEOUT,
            "{waited:?}"
        );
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
    let deadline = Instant::now() + system::SECRET_SERVICE_CONNECT_TIMEOUT * 4;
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

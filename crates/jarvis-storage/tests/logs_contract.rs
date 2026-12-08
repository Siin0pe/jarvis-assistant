//! The logger's start and its file names (JAR-212): the count it refuses,
//! a folder that is not a folder, and a `RUST_LOG` it cannot read.

use std::process::Command;

use jarvis_storage::StorageError;
use jarvis_storage::logs::{LOG_FILE, init};
use jarvis_storage::{LOG_FILES_KEPT, LogFiles};

#[test]
fn the_log_folder_and_the_current_file_are_as_asked() {
    let temp = tempfile::tempdir().unwrap();
    let files = LogFiles::new(temp.path(), 3).unwrap();
    assert_eq!(files.dir(), temp.path());
    assert_eq!(files.current(), temp.path().join(LOG_FILE));
    assert_eq!(files.files(), 3);
    assert_eq!(LOG_FILES_KEPT, 5);
}

#[test]
fn two_files_are_the_smallest_count() {
    assert!(LogFiles::new("logs", 2).is_ok());
    assert_eq!(LogFiles::new("logs", 2).unwrap().files(), 2);
    assert!(matches!(
        LogFiles::new("logs", 1),
        Err(StorageError::LogFiles(_))
    ));
    assert!(matches!(
        LogFiles::new("logs", 0),
        Err(StorageError::LogFiles(_))
    ));
}

/// The child process's marker of [`installing_the_logger_twice_is_refused`].
const TWICE_CHILD: &str = "JARVIS_TEST_LOGGER_TWICE_CHILD";

#[test]
fn installing_the_logger_twice_is_refused() {
    // A process has one logger; the second install says so instead of
    // panicking. Its own process: the logger is global, and `RUST_LOG` may
    // be set by whoever runs the tests.
    if std::env::var_os(TWICE_CHILD).is_some() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        let guard = init(&files).unwrap();
        assert!(matches!(init(&files), Err(StorageError::Logger(_))));
        drop(guard);
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "installing_the_logger_twice_is_refused"])
        .env(TWICE_CHILD, "1")
        .env_remove("RUST_LOG")
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

/// The child process's marker of [`a_rust_log_that_is_not_a_level_is_refused`].
const BAD_LEVEL_CHILD: &str = "JARVIS_TEST_BAD_LEVEL_CHILD";

#[test]
fn a_rust_log_that_is_not_a_level_is_refused() {
    if std::env::var_os(BAD_LEVEL_CHILD).is_some() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        assert!(matches!(init(&files), Err(StorageError::LogLevel(_))));
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_rust_log_that_is_not_a_level_is_refused"])
        .env(BAD_LEVEL_CHILD, "1")
        .env("RUST_LOG", "debg")
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

/// The child process's marker of [`a_rust_log_that_is_not_unicode_is_refused`].
#[cfg(unix)]
const NOT_UNICODE_CHILD: &str = "JARVIS_TEST_NOT_UNICODE_CHILD";

#[cfg(unix)]
#[test]
fn a_rust_log_that_is_not_unicode_is_refused() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    if std::env::var_os(NOT_UNICODE_CHILD).is_some() {
        let temp = tempfile::tempdir().unwrap();
        let files = LogFiles::new(temp.path(), LOG_FILES_KEPT).unwrap();
        assert!(matches!(init(&files), Err(StorageError::LogLevel(_))));
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_rust_log_that_is_not_unicode_is_refused"])
        .env(NOT_UNICODE_CHILD, "1")
        .env("RUST_LOG", OsStr::from_bytes(b"deb\xffg"))
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

/// The child process's marker of [`a_file_where_the_log_folder_should_be_is_an_io_error`].
const BLOCKED_FOLDER_CHILD: &str = "JARVIS_TEST_BLOCKED_LOG_FOLDER_CHILD";

#[test]
fn a_file_where_the_log_folder_should_be_is_an_io_error() {
    // Its own process, as the other logger tests: the logger is global and
    // `RUST_LOG` would be read before the folder.
    if std::env::var_os(BLOCKED_FOLDER_CHILD).is_some() {
        let temp = tempfile::tempdir().unwrap();
        let blocked = temp.path().join("logs");
        std::fs::write(&blocked, "").unwrap();
        let files = LogFiles::new(&blocked, LOG_FILES_KEPT).unwrap();
        assert!(matches!(init(&files), Err(StorageError::Io { .. })));
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_file_where_the_log_folder_should_be_is_an_io_error",
        ])
        .env(BLOCKED_FOLDER_CHILD, "1")
        .env_remove("RUST_LOG")
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

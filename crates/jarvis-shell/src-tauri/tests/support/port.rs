//! A free TCP port for a test's fake llama-server, claimed for this process
//! (JAR-263). The kernel's ephemeral choice alone is not enough: two test
//! processes can be handed the same port one after the other, and then race
//! to bind it. A port is therefore claimed by an exclusive lock on a file
//! under the system's temporary folder, shared by every test helper that
//! picks a port.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::OnceLock;

use parking_lot::Mutex;

/// The locked files, kept open for the process's life: dropping one would
/// release its port to another test process.
static CLAIMED: OnceLock<Mutex<Vec<File>>> = OnceLock::new();

fn claims() -> &'static Mutex<Vec<File>> {
    CLAIMED.get_or_init(|| Mutex::new(Vec::new()))
}

fn claims_folder() -> PathBuf {
    std::env::temp_dir().join("jarvis-test-ports")
}

/// Claims `port`; `false` when another process holds it.
fn claim(port: u16) -> io::Result<bool> {
    let folder = claims_folder();
    fs::create_dir_all(&folder)?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(format!("{port}.lock")))?;
    match file.try_lock() {
        Ok(()) => {
            claims().lock().push(file);
            Ok(true)
        }
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(err)) => Err(err),
    }
}

/// A port free now and claimed by this process, so no other test process
/// takes it before the fake server binds it.
pub(crate) fn free() -> u16 {
    loop {
        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(listener) => listener,
            Err(_) => continue,
        };
        let port = match listener.local_addr() {
            Ok(addr) => addr.port(),
            Err(_) => continue,
        };
        drop(listener);
        match claim(port) {
            Ok(true) => return port,
            Ok(false) => continue,
            // A system without working file locks: the ephemeral port is
            // still the best choice available.
            Err(_) => return port,
        }
    }
}

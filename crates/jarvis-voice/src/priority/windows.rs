//! Windows: the calling thread's priority relative to its process's class,
//! through `thread-priority` (`SetThreadPriority` and `GetThreadPriority`
//! on the calling thread's pseudo handle), so no `unsafe` of our own
//! (JAR-311).

use std::io;

use thread_priority::{
    Error, ThreadPriority, WinAPIThreadPriority, get_current_thread_priority,
    set_current_thread_priority,
};

use super::level::{Priority, Raised};

/// The priority the voice threads ask for (ADR-0035).
const VOICE: WinAPIThreadPriority = WinAPIThreadPriority::AboveNormal;

pub(super) fn raise_current() -> io::Result<Raised> {
    let before = thread_priority()?;
    if before < VOICE as i32 {
        set_current_thread_priority(ThreadPriority::Os(VOICE.into())).map_err(os_error)?;
    }
    Ok(Raised {
        before: Priority::Relative(before),
        after: Priority::Relative(thread_priority()?),
    })
}

pub(super) fn current() -> io::Result<Priority> {
    thread_priority().map(Priority::Relative)
}

/// The calling thread's priority, as Win32 numbers it (`2` is highest, `1`
/// above normal, `0` normal).
fn thread_priority() -> io::Result<i32> {
    let priority = get_current_thread_priority().map_err(os_error)?;
    let named = WinAPIThreadPriority::try_from(priority).map_err(os_error)?;
    Ok(named as i32)
}

/// The crate's error as the system's: a Win32 code stays one.
fn os_error(error: Error) -> io::Error {
    match error {
        Error::OS(code) => io::Error::from_raw_os_error(code),
        other => io::Error::other(other),
    }
}

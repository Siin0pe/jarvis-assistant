//! Windows: the calling thread's priority relative to its process's class.

use std::io;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows_sys::Win32::System::WindowsProgramming::THREAD_PRIORITY_ERROR_RETURN;

use super::level::{Priority, Raised};

pub(super) fn raise_current() -> io::Result<Raised> {
    let before = thread_priority()?;
    if before < THREAD_PRIORITY_ABOVE_NORMAL {
        // SAFETY: `GetCurrentThread` is a pseudo handle to the calling
        // thread, valid for the call and never closed.
        let done = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(Raised {
        before: Priority::Relative(before),
        after: Priority::Relative(thread_priority()?),
    })
}

pub(super) fn current() -> io::Result<Priority> {
    thread_priority().map(Priority::Relative)
}

fn thread_priority() -> io::Result<i32> {
    // SAFETY: as above, the calling thread's pseudo handle.
    let priority = unsafe { GetThreadPriority(GetCurrentThread()) };
    if i64::from(priority) == i64::from(THREAD_PRIORITY_ERROR_RETURN) {
        Err(io::Error::last_os_error())
    } else {
        Ok(priority)
    }
}

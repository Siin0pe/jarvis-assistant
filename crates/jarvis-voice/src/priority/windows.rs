//! Windows: the calling thread's priority relative to its process's class,
//! through `thread-priority` (`SetThreadPriority` and `GetThreadPriority`
//! on the calling thread's pseudo handle), and the process's quality of
//! service, through `windows-sys` (`SetProcessInformation`).
//!
//! Windows sets the quality of service of a process that owns a window from
//! that window: high in focus, medium visible without the focus, low
//! minimised or covered, where it lowers the processor's frequency
//! ([Quality of Service]). The voice is synthesized at about real time, so
//! a Jarvis on another screen than the window in use would speak slower
//! than it plays and fall silent. A voice thread therefore asks for
//! the high level for the whole process: the threads the speech libraries
//! start on their own (ONNX Runtime's, the synthesis's) keep it too.
//!
//! [Quality of Service]: https://learn.microsoft.com/en-us/windows/win32/procthread/quality-of-service

use std::io;

use thread_priority::{
    Error, ThreadPriority as OsThreadPriority, WinAPIThreadPriority, get_current_thread_priority,
    set_current_thread_priority,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation,
};

use super::contract::{PriorityError, ThreadPriority};
use super::level::{Priority, Raised};

/// The system's thread priority.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemPriority;

impl ThreadPriority for SystemPriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        raise_current().map_err(PriorityError)
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        current().map_err(PriorityError)
    }
}

/// The priority the voice threads ask for (ADR-0244).
const VOICE: WinAPIThreadPriority = WinAPIThreadPriority::AboveNormal;

/// The size Windows expects for [`PROCESS_POWER_THROTTLING_STATE`]: three
/// `u32`.
fn state_size() -> io::Result<u32> {
    u32::try_from(size_of::<PROCESS_POWER_THROTTLING_STATE>()).map_err(io::Error::other)
}

fn raise_current() -> io::Result<Raised> {
    let before = thread_priority()?;
    if before < VOICE as i32 {
        set_current_thread_priority(OsThreadPriority::Os(VOICE.into())).map_err(os_error)?;
    }
    // A process left to the system's levels still speaks, slower out of
    // focus: the thread's own priority is kept either way.
    if let Err(error) = keep_full_speed() {
        tracing::warn!(%error, "the voice may slow down when another window has the focus");
    }
    Ok(Raised {
        before: Priority::Relative(before),
        after: Priority::Relative(thread_priority()?),
    })
}

fn current() -> io::Result<Priority> {
    thread_priority().map(Priority::Relative)
}

/// The calling thread's priority, as Win32 numbers it (`2` is highest, `1`
/// above normal, `0` normal).
fn thread_priority() -> io::Result<i32> {
    let priority = get_current_thread_priority().map_err(os_error)?;
    let named = WinAPIThreadPriority::try_from(priority).map_err(os_error)?;
    Ok(named as i32)
}

/// Puts the process at the high quality of service whatever window has the
/// focus: the execution speed mechanism chosen (`ControlMask`) and turned
/// off (`StateMask` 0), Microsoft's own example of `SetProcessInformation`.
/// Asking again keeps it.
#[expect(
    unsafe_code,
    reason = "SetProcessInformation has no safe wrapper in a maintained crate; one call on the process's own pseudo handle (ADR-0244)"
)]
fn keep_full_speed() -> io::Result<()> {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    let size = state_size()?;
    // SAFETY: the pseudo handle of the calling process needs no closing,
    // and the pointer is to a live `PROCESS_POWER_THROTTLING_STATE` whose
    // size is the one passed; Windows only reads it.
    let done = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            size,
        )
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The crate's error as the system's: a Win32 code stays one.
fn os_error(error: Error) -> io::Error {
    match error {
        Error::OS(code) => io::Error::from_raw_os_error(code),
        other => io::Error::other(other),
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Threading::GetProcessInformation;

    use super::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, io, raise_current, state_size,
    };

    /// The process's power throttling, as Windows reads it back.
    #[expect(
        unsafe_code,
        reason = "GetProcessInformation has no safe wrapper in a maintained crate; one call on the process's own pseudo handle (ADR-0244)"
    )]
    fn power_throttling() -> io::Result<PROCESS_POWER_THROTTLING_STATE> {
        let mut state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ..PROCESS_POWER_THROTTLING_STATE::default()
        };
        let size = state_size()?;
        // SAFETY: as in `keep_full_speed`; Windows writes at most `size`
        // bytes into `state`, which lives until the call returns.
        let done = unsafe {
            GetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&raw mut state).cast(),
                size,
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(state)
    }

    #[test]
    fn a_raised_voice_thread_keeps_the_process_at_full_speed_out_of_focus() {
        std::thread::spawn(|| raise_current().unwrap())
            .join()
            .unwrap();
        let state = power_throttling().unwrap();
        assert_eq!(
            state.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            "the execution speed is the process's choice, not the system's"
        );
        assert_eq!(
            state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            0,
            "the execution speed is not throttled"
        );
    }
}

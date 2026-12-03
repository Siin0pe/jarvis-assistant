//! Windows only (ADR-0001): no console window for llama-server, and a job
//! object that kills it when Jarvis exits.
//!
//! A job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` terminates its
//! processes when its last handle closes. Windows closes that handle when
//! Jarvis exits, however it exits, so llama-server never outlives Jarvis and
//! keeps the GPU memory
//! ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information)).

#![allow(
    unsafe_code,
    reason = "job objects are only reachable through Win32 FFI"
)]

use std::io;
use std::mem::size_of;
use std::sync::{Mutex, PoisonError};

use tokio::process::Child;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::core::PCWSTR;

/// `CREATE_NO_WINDOW`: llama-server is a console program; without it a
/// console window would open next to the HUD.
pub(super) const CREATE_NO_WINDOW: u32 = windows::Win32::System::Threading::CREATE_NO_WINDOW.0;

/// The launcher's job, created at the first launch.
#[derive(Debug, Default)]
pub(super) struct LazyJob(Mutex<Option<KillOnCloseJob>>);

impl LazyJob {
    /// Puts `child` in the job, creating the job on first use.
    pub(super) fn assign(&self, child: &Child) -> io::Result<()> {
        let mut job = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if job.is_none() {
            *job = Some(KillOnCloseJob::new()?);
        }
        match job.as_ref() {
            Some(job) => job.assign(child),
            None => Err(io::Error::other("job object missing")),
        }
    }
}

/// A job object that kills its processes when it is closed.
#[derive(Debug)]
pub(super) struct KillOnCloseJob(HANDLE);

// SAFETY: a job object handle is a kernel handle, valid from any thread.
unsafe impl Send for KillOnCloseJob {}
// SAFETY: the handle is only passed to thread-safe Win32 calls.
unsafe impl Sync for KillOnCloseJob {}

impl KillOnCloseJob {
    /// Creates an unnamed job object with the kill-on-close limit.
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: no security attributes and no name: both are optional.
        let handle = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(io::Error::from)?;
        let job = Self(handle);

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
            .map_err(io::Error::other)?;
        // SAFETY: `info` is a valid JOBOBJECT_EXTENDED_LIMIT_INFORMATION and
        // `size` is its exact size; the call only reads it.
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        }
        .map_err(io::Error::from)?;
        Ok(job)
    }

    /// Puts `child` in the job.
    pub(super) fn assign(&self, child: &Child) -> io::Result<()> {
        let process = child
            .raw_handle()
            .ok_or_else(|| io::Error::other("llama-server exited before joining the job"))?;
        // SAFETY: both handles are open: the job is owned by `self`, the
        // process handle by `child`, which outlives this call.
        unsafe { AssignProcessToJobObject(self.0, HANDLE(process)) }.map_err(io::Error::from)
    }
}

impl Drop for KillOnCloseJob {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `new` and is closed only here.
        // Closing it kills the processes still in the job.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::time::Duration;

    #[tokio::test]
    async fn closing_the_job_kills_its_processes() {
        let mut child = tokio::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .stdout(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let job = KillOnCloseJob::new().unwrap();
        job.assign(&child).unwrap();

        // Still running while the job is open.
        assert!(child.try_wait().unwrap().is_none());

        // `ping -n 30` runs about 30 s: ending within 10 s means it was
        // killed. Its exit code says nothing: a process killed by closing
        // its job can report 0.
        drop(job);
        tokio::time::timeout(Duration::from_secs(10), child.wait())
            .await
            .expect("the process outlived its job")
            .unwrap();
    }
}

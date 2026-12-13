//! Windows: a child runs without a console window, in a job object
//! that kills it, and every process it started, when the job closes.
//!
//! The job closes when the process handle is dropped, and also when Jarvis
//! exits, is killed or crashes: Windows closes its handles then. `process-wrap`
//! starts the process suspended, puts it in the job, then resumes it, so
//! nothing it starts can escape the job. A Jarvis killed between the start
//! and the job leaves the child suspended and outside any job of its own: it
//! runs nothing, but holds its program open, so the installer and the
//! uninstaller stop every process of the installation folder
//! (`jarvis-shell/src-tauri/windows/installer-hooks.nsh`).

use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject};

/// `CREATE_NO_WINDOW`: a console program without a console window
/// ([Process Creation Flags](https://learn.microsoft.com/windows/win32/procthread/process-creation-flags)).
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Adds the Windows wrappers to `command`. With `KillOnDrop` also set, the
/// job is created with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
pub(super) fn wrap(command: &mut CommandWrap) {
    command
        .wrap(CreationFlags(CREATE_NO_WINDOW))
        .wrap(JobObject);
}

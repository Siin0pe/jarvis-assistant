//! The voice threads run above other programs (ADR-0032, decision 4): under
//! a load at their own priority, Coqui's first sound took 2.6 times longer.
//!
//! Each system raises a thread its own way, as far as it lets a program
//! without administrator rights ([ADR-0035]):
//!
//! - Windows: `THREAD_PRIORITY_ABOVE_NORMAL`, one step above the other
//!   threads of its priority class.
//! - Linux: nice [`VOICE_NICE`], or the lowest the process's `RLIMIT_NICE`
//!   allows (often none: the thread then stays at its nice value).
//! - macOS: the quality of service class `QOS_CLASS_USER_INTERACTIVE`.
//!
//! [ADR-0035]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0035-speech-engine-voices-and-priority.md

use std::fmt;

#[cfg(target_os = "linux")]
#[path = "priority/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "priority/macos.rs"]
#[expect(
    unsafe_code,
    reason = "the QoS calls of libpthread have no safe wrapper in a maintained crate (ADR-0035)"
)]
mod system;
#[cfg(windows)]
#[path = "priority/windows.rs"]
#[expect(
    unsafe_code,
    reason = "two Win32 calls on the calling thread's pseudo handle (ADR-0035)"
)]
mod system;

/// The nice value a voice thread asks for on Linux: 10 steps above a
/// program at the default 0, the gap the bench measured with the load
/// niced to 10 and the voice at 0 (ADR-0032).
pub const VOICE_NICE: i32 = -10;

/// A thread's scheduling priority, as its system states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Priority {
    /// Windows: the priority relative to the process's class
    /// (`GetThreadPriority`): 0 is normal, 1 above normal.
    Relative(i32),
    /// Linux: the nice value, from -20 (first served) to 19.
    Nice(i32),
    /// macOS: the quality of service class (`qos_class_t`), such as `0x21`
    /// for `QOS_CLASS_USER_INTERACTIVE`.
    QosClass(u32),
}

/// What [`ThreadPriority::raise_current`] obtained: compare `after` with
/// `before` to know whether the system let the thread rise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Raised {
    /// The thread's priority before.
    pub before: Priority,
    /// Its priority after, read back from the system.
    pub after: Priority,
}

/// Why a thread's priority could not be read or changed.
#[derive(Debug, thiserror::Error)]
#[error("thread priority: {0}")]
pub struct PriorityError(#[source] pub std::io::Error);

/// Raises a thread above other programs, behind a trait so the system's
/// call stays in one module per system.
pub trait ThreadPriority: Send + Sync + fmt::Debug {
    /// Raises the calling thread above other programs, as far as the system
    /// lets this process without administrator rights. Never lowers it.
    ///
    /// # Errors
    ///
    /// A [`PriorityError`] when the system refuses to read or change the
    /// priority for another reason than missing rights.
    fn raise_current(&self) -> Result<Raised, PriorityError>;

    /// The calling thread's priority.
    ///
    /// # Errors
    ///
    /// A [`PriorityError`] when the system cannot read it.
    fn current(&self) -> Result<Priority, PriorityError>;
}

/// The system's thread priority.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemPriority;

impl ThreadPriority for SystemPriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        system::raise_current().map_err(PriorityError)
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        system::current().map_err(PriorityError)
    }
}

/// Raises the calling voice thread and logs what it obtained: a thread the
/// system keeps at its priority still speaks, only later under load.
pub(crate) fn raise_voice_thread(priority: &dyn ThreadPriority) {
    match priority.raise_current() {
        Ok(Raised { before, after }) if before == after => {
            tracing::info!(?after, "the system kept the voice thread's priority");
        }
        Ok(Raised { before, after }) => {
            tracing::debug!(?before, ?after, "voice thread raised");
        }
        Err(error) => tracing::warn!(%error, "cannot raise the voice thread"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a voice thread must obtain on this system, read with the
    /// system's own call rather than through [`SystemPriority`].
    #[cfg(target_os = "linux")]
    fn expected(before: Priority) -> Priority {
        use rustix::process::{Resource, getrlimit};
        use rustix::thread::{CapabilitySet, capabilities};
        let Priority::Nice(before) = before else {
            panic!("Linux states a nice value, got {before:?}");
        };
        // The lowest the process may take: -20 with `CAP_SYS_NICE`, else
        // what `RLIMIT_NICE` allows (nothing at 0, a desktop session's and
        // a container's default).
        let nice_capable = capabilities(None)
            .unwrap()
            .effective
            .contains(CapabilitySet::SYS_NICE);
        let lowest = match getrlimit(Resource::Nice).current {
            _ if nice_capable => -20,
            None => -20,
            Some(limit) => 20 - i32::try_from(limit.min(40)).unwrap(),
        };
        Priority::Nice(before.min(lowest.max(VOICE_NICE)))
    }

    #[cfg(target_os = "macos")]
    fn expected(_before: Priority) -> Priority {
        Priority::QosClass(0x21)
    }

    #[cfg(windows)]
    fn expected(_before: Priority) -> Priority {
        Priority::Relative(1)
    }

    #[test]
    fn a_voice_thread_gets_the_priority_the_system_allows_and_reads_it_back() {
        let (raised, read_back, other) = std::thread::scope(|scope| {
            let voice = scope.spawn(|| {
                let raised = SystemPriority.raise_current().unwrap();
                (raised, SystemPriority.current().unwrap())
            });
            let (raised, read_back) = voice.join().unwrap();
            // Another thread started after keeps its own priority.
            let other = scope.spawn(|| SystemPriority.current().unwrap());
            (raised, read_back, other.join().unwrap())
        });
        assert_eq!(raised.after, expected(raised.before), "{raised:?}");
        assert_eq!(read_back, raised.after);
        assert_eq!(other, raised.before, "only the calling thread rises");
    }

    #[test]
    fn raising_twice_keeps_the_priority() {
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let first = SystemPriority.raise_current().unwrap();
                    let second = SystemPriority.raise_current().unwrap();
                    assert_eq!(second.before, first.after);
                    assert_eq!(second.after, first.after);
                })
                .join()
                .unwrap();
        });
    }
}
